use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone)]
pub struct EnvironmentStatus {
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
    pub yt_dlp: Option<PathBuf>,
    pub demucs_python: Option<PathBuf>,
}

impl EnvironmentStatus {
    pub fn is_ready_for_local(&self) -> bool {
        self.ffmpeg.is_some() && self.demucs_python.is_some()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_ready_for_url(&self) -> bool {
        self.is_ready_for_local() && self.yt_dlp.is_some()
    }
}

pub fn executable_name(base: &str) -> String {
    if cfg!(windows) && !base.ends_with(".exe") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

pub fn find_binary_in(name: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    let exe = executable_name(name);
    for dir in search_dirs {
        let candidate = dir.join(&exe);
        if candidate.is_file() {
            return Some(candidate);
        }
        let plain = dir.join(name);
        if plain.is_file() {
            return Some(plain);
        }
    }

    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn default_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.to_path_buf());
        dirs.push(parent.join("bin"));
    }
    if let Ok(cwd) = env::current_dir() {
        dirs.push(cwd.join("bin"));
        dirs.push(
            cwd.join(".venv")
                .join(if cfg!(windows) { "Scripts" } else { "bin" }),
        );
    }
    if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
        dirs.push(home.join(".local").join("bin"));
    }
    dirs
}

pub fn find_binary(name: &str) -> Option<PathBuf> {
    find_binary_in(name, &default_search_dirs())
}

pub fn app_venv_dir() -> Option<PathBuf> {
    let proj = directories::ProjectDirs::from("com", "omerseyfettinozd", "music-shredder")?;
    Some(proj.data_local_dir().join("venv"))
}

pub fn venv_python_path(venv_dir: &Path) -> PathBuf {
    if cfg!(windows) {
        venv_dir.join("Scripts").join("python.exe")
    } else {
        venv_dir.join("bin").join("python3")
    }
}

pub fn find_demucs_python() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(venv) = app_venv_dir() {
        candidates.push(venv_python_path(&venv));
    }
    if let Ok(cwd) = env::current_dir() {
        if cfg!(windows) {
            candidates.push(cwd.join(".venv").join("Scripts").join("python.exe"));
            candidates.push(cwd.join("python_env").join("python.exe"));
        } else {
            candidates.push(cwd.join(".venv").join("bin").join("python3"));
            candidates.push(cwd.join("python_env").join("bin").join("python3"));
        }
    }
    for name in ["python3", "python"] {
        if let Some(p) = find_binary(name) {
            candidates.push(p);
        }
    }

    for py in candidates {
        if !py.is_file() {
            continue;
        }
        let ok = Command::new(&py)
            .args([
                "-c",
                "import importlib.util, sys; sys.exit(0 if importlib.util.find_spec('demucs') else 1)",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            return Some(py);
        }
    }
    None
}

pub fn check_environment() -> EnvironmentStatus {
    EnvironmentStatus {
        ffmpeg: find_binary("ffmpeg"),
        ffprobe: find_binary("ffprobe"),
        yt_dlp: find_binary("yt-dlp"),
        demucs_python: find_demucs_python(),
    }
}

pub fn install_demucs_venv(mut on_log: impl FnMut(&str)) -> Result<PathBuf, String> {
    let venv_dir = app_venv_dir().ok_or("Could not resolve local data directory.")?;
    let base_python = find_binary("python3")
        .or_else(|| find_binary("python"))
        .ok_or("Python 3 was not found on PATH. Install Python 3.10+ first.")?;

    if let Some(parent) = venv_dir.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating data directory: {e}"))?;
    }

    let venv_py = venv_python_path(&venv_dir);
    if !venv_py.is_file() {
        on_log(&format!(
            "Creating isolated Python environment at {}...",
            venv_dir.display()
        ));
        let mut cmd = Command::new(&base_python);
        cmd.args(["-m", "venv", &venv_dir.to_string_lossy()]);
        apply_no_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("Failed creating venv: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "venv creation failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }

    on_log("Installing Demucs AI engine (this may take a few minutes)...");
    let mut pip_cmd = Command::new(&venv_py);
    pip_cmd.args(["-m", "pip", "install", "--upgrade", "pip", "demucs", "numpy"]);
    apply_no_window(&mut pip_cmd);
    let out = pip_cmd
        .output()
        .map_err(|e| format!("Failed running pip: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Demucs install failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    on_log("Demucs AI engine installed successfully!");
    Ok(venv_py)
}

pub fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

pub fn prepend_path_dir(dir: &Path) -> String {
    let existing = env::var("PATH").unwrap_or_default();
    if existing.is_empty() {
        dir.to_string_lossy().into_owned()
    } else {
        let sep = if cfg!(windows) { ";" } else { ":" };
        format!("{}{sep}{existing}", dir.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn find_binary_in_custom_dir() {
        let dir = env::temp_dir().join("music_shredder_tools_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");

        let bin = dir.join(executable_name("ffmpeg"));
        fs::write(&bin, b"stub").expect("write");

        let found = find_binary_in("ffmpeg", std::slice::from_ref(&dir));
        assert_eq!(found.as_deref(), Some(bin.as_path()));
        assert!(
            find_binary_in("definitely_missing_tool_123", std::slice::from_ref(&dir)).is_none()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn environment_readiness_logic() {
        let local_only = EnvironmentStatus {
            ffmpeg: Some(PathBuf::from("/usr/bin/ffmpeg")),
            ffprobe: None,
            yt_dlp: None,
            demucs_python: Some(PathBuf::from("/usr/bin/python3")),
        };
        assert!(local_only.is_ready_for_local());
        assert!(!local_only.is_ready_for_url());
    }
}
