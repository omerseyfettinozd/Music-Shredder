//! Bridge to the Python separation engine (`engine/worker.py`).
//!
//! The worker is embedded in the binary, written into the app data folder and
//! run with the app's own isolated venv, so a single executable carries both.

use crate::tools::{app_data_dir, apply_no_window, find_binary, prepend_path_dir};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const WORKER_SOURCE: &str = include_str!("../engine/worker.py");

#[derive(Debug, Clone, Default)]
pub struct EngineInfo {
    pub python: Option<PathBuf>,
    pub ready: bool,
    pub device: String,
    pub cuda: bool,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum WorkerMsg {
    Plan {
        stages: Vec<String>,
    },
    Stage {
        id: String,
        label: String,
    },
    Progress {
        stage: String,
        fraction: f32,
    },
    Log {
        message: String,
    },
    Done {
        stems: BTreeMap<String, PathBuf>,
    },
    Error {
        message: String,
    },
    Check {
        ok: bool,
        #[serde(default)]
        cuda: bool,
        #[serde(default)]
        device: String,
        #[serde(default)]
        error: Option<String>,
    },
}

pub fn venv_dir() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join("venv"))
}

pub fn model_dir() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join("models"))
}

pub fn venv_python(venv: &Path) -> PathBuf {
    if cfg!(windows) {
        venv.join("Scripts").join("python.exe")
    } else {
        venv.join("bin").join("python3")
    }
}

/// Write the embedded worker next to the venv (only when it changed).
pub fn worker_path() -> Result<PathBuf, String> {
    let dir = app_data_dir().ok_or("Could not resolve app data directory")?;
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = dir.join("worker.py");
    let current = fs::read_to_string(&path).unwrap_or_default();
    if current != WORKER_SOURCE {
        fs::write(&path, WORKER_SOURCE).map_err(|e| format!("Cannot write worker: {e}"))?;
    }
    Ok(path)
}

pub fn probe() -> EngineInfo {
    let Some(py) = venv_dir().map(|v| venv_python(&v)).filter(|p| p.is_file()) else {
        return EngineInfo {
            error: Some("AI engine is not installed yet.".into()),
            ..Default::default()
        };
    };
    let mut info = EngineInfo {
        python: Some(py.clone()),
        ..Default::default()
    };
    let worker = match worker_path() {
        Ok(w) => w,
        Err(e) => {
            info.error = Some(e);
            return info;
        }
    };
    let mut cmd = Command::new(&py);
    cmd.arg(&worker).arg("--check").stderr(Stdio::null());
    apply_no_window(&mut cmd);
    match cmd.output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let msg = text
                .lines()
                .rev()
                .find_map(|l| serde_json::from_str::<WorkerMsg>(l).ok());
            match msg {
                Some(WorkerMsg::Check {
                    ok,
                    cuda,
                    device,
                    error,
                }) => {
                    info.ready = ok;
                    info.cuda = cuda;
                    info.device = device;
                    info.error = error;
                }
                _ => info.error = Some("Engine check returned no result.".into()),
            }
        }
        Err(e) => info.error = Some(format!("Cannot run engine python: {e}")),
    }
    info
}

fn run_logged(cmd: &mut Command, on_log: &mut impl FnMut(&str)) -> Result<(), String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    apply_no_window(cmd);
    let mut child = cmd.spawn().map_err(|e| format!("Failed to start: {e}"))?;
    let stderr = child.stderr.take();
    let err_thread = thread::spawn(move || {
        let mut tail = Vec::new();
        if let Some(s) = stderr {
            for line in BufReader::new(s).lines().map_while(Result::ok) {
                tail.push(line);
                if tail.len() > 12 {
                    tail.remove(0);
                }
            }
        }
        tail
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let t = line.trim();
            if t.starts_with("Collecting") || t.starts_with("Successfully") {
                on_log(t);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let tail = err_thread.join().unwrap_or_default();
    if status.success() {
        Ok(())
    } else {
        Err(tail.join("\n"))
    }
}

fn has_nvidia_gpu() -> bool {
    find_binary("nvidia-smi").is_some()
}

/// A real Python interpreter for creating the venv. On Windows the `py`
/// launcher comes first and the Microsoft Store aliases in `WindowsApps`
/// (which only open the Store) are skipped.
fn find_base_python() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["py", "python", "python3"]
    } else {
        &["python3", "python"]
    };
    names
        .iter()
        .filter_map(|n| find_binary(n))
        .find(|p| !p.to_string_lossy().contains("WindowsApps"))
}

/// Create the isolated venv and install audio-separator with GPU support.
pub fn install(mut on_log: impl FnMut(&str)) -> Result<PathBuf, String> {
    let venv = venv_dir().ok_or("Could not resolve local data directory.")?;
    let base_python = find_base_python().ok_or(
        "Python 3.10+ was not found. Install it from python.org (tick \"Add to PATH\") and retry.",
    )?;

    if let Some(parent) = venv.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating data directory: {e}"))?;
    }
    let py = venv_python(&venv);
    if !py.is_file() {
        on_log(&format!(
            "Creating Python environment at {}",
            venv.display()
        ));
        run_logged(
            Command::new(&base_python).args(["-m", "venv", &venv.to_string_lossy()]),
            &mut on_log,
        )?;
    }

    let pip = |args: &[&str], on_log: &mut dyn FnMut(&str)| -> Result<(), String> {
        let mut cmd = Command::new(&py);
        cmd.args(["-m", "pip", "install", "--upgrade", "--progress-bar", "off"])
            .args(args);
        run_logged(&mut cmd, &mut |l: &str| on_log(l))
    };

    on_log("Upgrading pip…");
    pip(&["pip"], &mut on_log)?;

    let gpu = has_nvidia_gpu();
    if gpu && cfg!(windows) {
        // PyPI ships CPU-only torch wheels for Windows; pull the CUDA build.
        on_log("Installing PyTorch with CUDA (large download)…");
        pip(
            &[
                "torch",
                "--index-url",
                "https://download.pytorch.org/whl/cu128",
            ],
            &mut on_log,
        )?;
    }

    let extra = if gpu {
        "audio-separator[gpu]"
    } else {
        "audio-separator[cpu]"
    };
    on_log(&format!(
        "Installing {extra} (RoFormer + Demucs models)… this can take several minutes"
    ));
    pip(&[extra, "audioread", "soundfile", "numpy"], &mut on_log)?;
    // audio-separator pins beartype<0.19, which breaks on Python 3.14+.
    on_log("Applying compatibility fixes…");
    pip(&["beartype>=0.22"], &mut on_log)?;

    worker_path()?;
    let info = probe();
    if !info.ready {
        return Err(info
            .error
            .unwrap_or_else(|| "Engine self-check failed.".into()));
    }
    on_log(&format!("AI engine ready on {}", info.device));
    Ok(py)
}

pub struct EngineJob<'a> {
    pub input: &'a Path,
    pub output_dir: &'a Path,
    pub quality: &'a str,
    pub stems: u8,
    pub keep_temp: bool,
}

pub enum EngineEvent {
    Plan(Vec<String>),
    Stage(String, String),
    Progress(String, f32),
    Log(String),
}

/// Run one separation job; returns stem name -> wav path.
pub fn run(
    python: &Path,
    ffmpeg: Option<&Path>,
    job: &EngineJob,
    cancel: &Arc<AtomicBool>,
    mut on_event: impl FnMut(EngineEvent),
) -> Result<BTreeMap<String, PathBuf>, String> {
    let worker = worker_path()?;
    let models = model_dir().ok_or("Could not resolve model directory")?;
    fs::create_dir_all(job.output_dir).map_err(|e| e.to_string())?;

    let job_json = serde_json::json!({
        "input": job.input,
        "output_dir": job.output_dir,
        "quality": job.quality,
        "stems": job.stems,
        "model_dir": models,
        "keep_temp": job.keep_temp,
    });
    let job_file = job.output_dir.join(".shred_job.json");
    fs::write(&job_file, job_json.to_string()).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(python);
    cmd.arg(&worker)
        .arg(&job_file)
        .env("PYTHONUNBUFFERED", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = ffmpeg.and_then(Path::parent) {
        cmd.env("PATH", prepend_path_dir(dir));
    }
    apply_no_window(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start engine: {e}"))?;
    let stdout = child.stdout.take().ok_or("No engine stdout")?;
    let stderr = child.stderr.take();
    let child: Arc<Mutex<Child>> = Arc::new(Mutex::new(child));

    // Watchdog: kill the engine promptly on cancel, even mid model-load.
    let finished = Arc::new(AtomicBool::new(false));
    let watchdog = {
        let (child, cancel, finished) = (child.clone(), cancel.clone(), finished.clone());
        thread::spawn(move || {
            while !finished.load(Ordering::Relaxed) {
                if cancel.load(Ordering::Relaxed) {
                    if let Ok(mut c) = child.lock() {
                        let _ = c.kill();
                    }
                    break;
                }
                thread::sleep(Duration::from_millis(120));
            }
        })
    };
    let err_tail = thread::spawn(move || {
        let mut tail: Vec<String> = Vec::new();
        if let Some(s) = stderr {
            for line in BufReader::new(s).lines().map_while(Result::ok) {
                if !line.trim().is_empty() {
                    tail.push(line);
                    if tail.len() > 20 {
                        tail.remove(0);
                    }
                }
            }
        }
        tail
    });

    let mut result = None;
    let mut error = None;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        match serde_json::from_str::<WorkerMsg>(&line) {
            Ok(WorkerMsg::Plan { stages }) => on_event(EngineEvent::Plan(stages)),
            Ok(WorkerMsg::Stage { id, label }) => on_event(EngineEvent::Stage(id, label)),
            Ok(WorkerMsg::Progress { stage, fraction }) => {
                on_event(EngineEvent::Progress(stage, fraction))
            }
            Ok(WorkerMsg::Log { message }) => on_event(EngineEvent::Log(message)),
            Ok(WorkerMsg::Done { stems }) => result = Some(stems),
            Ok(WorkerMsg::Error { message }) => error = Some(message),
            Ok(WorkerMsg::Check { .. }) => {}
            Err(_) => {
                if !line.trim().is_empty() {
                    on_event(EngineEvent::Log(line));
                }
            }
        }
    }

    let status = child.lock().map_err(|_| "engine lock")?.wait();
    finished.store(true, Ordering::Relaxed);
    let _ = watchdog.join();
    let tail = err_tail.join().unwrap_or_default();
    let _ = fs::remove_file(&job_file);

    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".into());
    }
    if let Some(stems) = result {
        return Ok(stems);
    }
    let detail = error.unwrap_or_else(|| {
        let code = status.map(|s| s.to_string()).unwrap_or_default();
        format!("Engine exited ({code}): {}", tail.join(" | "))
    });
    Err(detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_worker_protocol() {
        let m: WorkerMsg =
            serde_json::from_str(r#"{"type":"progress","stage":"vocals","fraction":0.5}"#)
                .expect("parse");
        assert!(matches!(m, WorkerMsg::Progress { fraction, .. } if (fraction - 0.5).abs() < 1e-6));
        let m: WorkerMsg =
            serde_json::from_str(r#"{"type":"done","stems":{"vocals":"/a/vocals.wav"}}"#)
                .expect("parse");
        assert!(matches!(m, WorkerMsg::Done { stems } if stems.contains_key("vocals")));
        let m: WorkerMsg = serde_json::from_str(
            r#"{"type":"check","ok":true,"cuda":true,"device":"GPU","protocol":3}"#,
        )
        .expect("parse");
        assert!(matches!(m, WorkerMsg::Check { ok: true, .. }));
    }

    #[test]
    fn worker_is_embedded() {
        assert!(WORKER_SOURCE.contains("PROTOCOL_VERSION"));
    }
}
