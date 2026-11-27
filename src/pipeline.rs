use crate::config::{AudioFormat, Quality, StemSet};
use crate::converter::{export_stem, prepare_source};
use crate::downloader::download_audio;
use crate::engine::{self, EngineEvent, EngineJob};
use crate::tools::{find_binary, sanitize_name};
use crate::waveform::wav_peaks;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone)]
pub struct ShredRequest {
    pub source: String,
    pub output_dir: PathBuf,
    pub output_format: AudioFormat,
    pub quality: Quality,
    pub stems: StemSet,
    pub keep_temp: bool,
}

impl ShredRequest {
    pub fn is_url(&self) -> bool {
        let s = self.source.trim();
        s.starts_with("http://") || s.starts_with("https://")
    }

    pub fn display_name(&self) -> String {
        if self.is_url() {
            self.source.trim().to_string()
        } else {
            Path::new(self.source.trim())
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.source.clone())
        }
    }
}

#[derive(Debug, Clone)]
pub struct StemOutput {
    pub name: String,
    pub path: PathBuf,
    pub peaks: Vec<(f32, f32)>,
}

#[derive(Debug, Clone)]
pub struct ShredResult {
    pub title: String,
    pub folder: PathBuf,
    pub duration: f32,
    pub stems: Vec<StemOutput>,
}

#[derive(Debug, Clone)]
pub enum JobUpdate {
    Title(String),
    Progress { overall: f32, stage: String },
    Log(String),
}

/// Fixed display order of stems in results.
pub fn stem_rank(name: &str) -> usize {
    [
        "vocals",
        "instrumental",
        "drums",
        "bass",
        "guitar",
        "piano",
        "other",
    ]
    .iter()
    .position(|n| *n == name)
    .unwrap_or(99)
}

/// Overall progress layout: download 0-10, prepare 10-13, engine 13-92, export 92-100.
struct Progress<'a, F: FnMut(JobUpdate)> {
    emit: &'a mut F,
    stages: Vec<String>,
    stage_label: String,
}

impl<F: FnMut(JobUpdate)> Progress<'_, F> {
    fn set(&mut self, overall: f32, stage: &str) {
        (self.emit)(JobUpdate::Progress {
            overall: overall.clamp(0.0, 1.0),
            stage: stage.to_string(),
        });
    }

    fn engine(&mut self, stage: &str, fraction: f32) {
        let n = self.stages.len().max(1) as f32;
        let idx = self.stages.iter().position(|s| s == stage).unwrap_or(0) as f32;
        let local = (idx + fraction.clamp(0.0, 1.0)) / n;
        let label = self.stage_label.clone();
        self.set(0.13 + local * 0.79, &label);
    }
}

pub fn run_pipeline(
    req: &ShredRequest,
    cancel: &Arc<AtomicBool>,
    mut emit: impl FnMut(JobUpdate),
) -> Result<ShredResult, String> {
    let check_cancel = || {
        if cancel.load(Ordering::Relaxed) {
            Err("Cancelled.".to_string())
        } else {
            Ok(())
        }
    };
    check_cancel()?;

    let ffmpeg = find_binary("ffmpeg").ok_or("FFmpeg not found on PATH. Please install FFmpeg.")?;
    let info = engine::probe();
    let python = match (info.ready, info.python) {
        (true, Some(p)) => p,
        _ => {
            return Err(info
                .error
                .unwrap_or_else(|| "AI engine is not ready. Install it first.".into()));
        }
    };

    fs::create_dir_all(&req.output_dir)
        .map_err(|e| format!("Could not create output directory: {e}"))?;
    let temp_dir = req.output_dir.join(".shredder_tmp");

    let mut progress = Progress {
        emit: &mut emit,
        stages: vec![],
        stage_label: String::new(),
    };

    // 1. Source
    let input = if req.is_url() {
        let yt = find_binary("yt-dlp").ok_or("yt-dlp not found. Install yt-dlp for URLs.")?;
        progress.set(0.01, "Downloading");
        (progress.emit)(JobUpdate::Log(format!("Downloading {}", req.source.trim())));
        download_audio(
            &yt,
            Some(&ffmpeg),
            &req.source,
            &temp_dir.join("download"),
            cancel,
            |pct, _| progress.set(pct / 100.0 * 0.10, "Downloading"),
        )?
    } else {
        let p = PathBuf::from(req.source.trim());
        if !p.is_file() {
            return Err(format!("Input file not found: {}", p.display()));
        }
        p
    };
    check_cancel()?;

    let title = sanitize_name(
        &input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "track".into()),
    );
    (progress.emit)(JobUpdate::Title(title.clone()));
    let folder = req.output_dir.join(&title);
    fs::create_dir_all(&folder).map_err(|e| format!("Cannot create {}: {e}", folder.display()))?;

    // 2. Decode to float wav
    progress.set(0.10, "Decoding source");
    let prepared = temp_dir.join(format!("{title}.wav"));
    prepare_source(&ffmpeg, &input, &prepared)?;
    check_cancel()?;

    // 3. Separate
    progress.set(0.13, "Loading AI models");
    let job = EngineJob {
        input: &prepared,
        output_dir: &folder,
        quality: req.quality.id(),
        stems: req.stems.count(),
        keep_temp: req.keep_temp,
    };
    let stems = engine::run(&python, Some(&ffmpeg), &job, cancel, |ev| match ev {
        EngineEvent::Plan(stages) => progress.stages = stages,
        EngineEvent::Stage(id, label) => {
            progress.stage_label = match id.as_str() {
                "stems" => "Splitting instruments".into(),
                "write" => "Writing stems".into(),
                _ => "Isolating vocals".into(),
            };
            (progress.emit)(JobUpdate::Log(label));
            if id != "write" {
                progress.engine(&id, 0.0);
            }
        }
        EngineEvent::Progress(stage, f) => progress.engine(&stage, f),
        EngineEvent::Log(msg) => (progress.emit)(JobUpdate::Log(msg)),
    });

    if !req.keep_temp {
        let _ = fs::remove_dir_all(&temp_dir);
    }
    let stems = stems?;
    check_cancel()?;

    // 4. Peaks + export
    let mut ordered: Vec<(String, PathBuf)> = stems.into_iter().collect();
    ordered.sort_by_key(|(n, _)| stem_rank(n));
    let total = ordered.len().max(1) as f32;
    let mut outputs = Vec::new();
    let mut duration = 0.0;
    for (i, (name, wav)) in ordered.into_iter().enumerate() {
        progress.set(
            0.92 + 0.08 * (i as f32 / total),
            &format!("Encoding .{}", req.output_format.ext()),
        );
        let (peaks, dur) = wav_peaks(&wav).unwrap_or_default();
        duration = f32::max(duration, dur);
        let path = export_stem(&ffmpeg, &wav, req.output_format)?;
        outputs.push(StemOutput { name, path, peaks });
        check_cancel()?;
    }
    progress.set(1.0, "Done");

    Ok(ShredResult {
        title,
        folder,
        duration,
        stems: outputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_respects_pre_cancel() {
        let cancel = Arc::new(AtomicBool::new(true));
        let req = ShredRequest {
            source: "nonexistent.wav".into(),
            output_dir: std::env::temp_dir().join("music_shredder_out"),
            output_format: AudioFormat::Mp3,
            quality: Quality::High,
            stems: StemSet::Four,
            keep_temp: false,
        };
        let err = run_pipeline(&req, &cancel, |_| {}).expect_err("cancelled");
        assert!(err.contains("Cancelled"));
    }

    #[test]
    fn request_kind_and_names() {
        let mut req = ShredRequest {
            source: " https://youtu.be/x ".into(),
            output_dir: PathBuf::new(),
            output_format: AudioFormat::Flac,
            quality: Quality::Fast,
            stems: StemSet::Two,
            keep_temp: false,
        };
        assert!(req.is_url());
        req.source = "/music/My Song.flac".into();
        assert!(!req.is_url());
        assert_eq!(req.display_name(), "My Song");
        assert!(stem_rank("vocals") < stem_rank("drums"));
        assert!(stem_rank("drums") < stem_rank("other"));
    }
}
