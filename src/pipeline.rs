use crate::config::{AudioFormat, SeparationPreset};
use crate::converter::convert_folder;
use crate::downloader::download_audio;
use crate::separator::separate_audio;
use crate::tools::check_environment;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

#[derive(Debug, Clone)]
pub struct ShredRequest {
    pub source: String,
    pub is_local_file: bool,
    pub output_dir: PathBuf,
    pub output_format: AudioFormat,
    pub preset: SeparationPreset,
    pub keep_temp: bool,
}

#[derive(Debug, Clone)]
pub enum PipelineEvent {
    Progress(f32, String),
    Log(String),
    Done(PathBuf, Vec<PathBuf>),
    Error(String),
    SetupComplete(Result<PathBuf, String>),
}

pub fn run_pipeline(
    req: &ShredRequest,
    cancel: &Arc<AtomicBool>,
    tx: Option<&Sender<PipelineEvent>>,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let emit = |pct: f32, msg: &str| {
        if let Some(sender) = tx {
            let _ = sender.send(PipelineEvent::Progress(
                pct.clamp(0.0, 100.0),
                msg.to_string(),
            ));
        }
    };
    let log = |msg: &str| {
        if let Some(sender) = tx {
            let _ = sender.send(PipelineEvent::Log(msg.to_string()));
        }
    };

    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled before start.".to_string());
    }

    let env = check_environment();
    let ffmpeg_bin = env
        .ffmpeg
        .ok_or_else(|| "FFmpeg not found on PATH. Please install FFmpeg.".to_string())?;
    let demucs_py = env.demucs_python.ok_or_else(|| {
        "Demucs Python module not found. Install it with `pip install demucs`.".to_string()
    })?;

    fs::create_dir_all(&req.output_dir)
        .map_err(|e| format!("Could not create output directory: {e}"))?;

    let temp_dir = req.output_dir.join("temp_downloads");
    let mut downloaded_temp = false;

    let input_audio = if req.is_local_file {
        let p = PathBuf::from(req.source.trim());
        if !p.is_file() {
            return Err(format!("Input file not found: {}", p.display()));
        }
        emit(20.0, &format!("Loaded local file: {}", p.display()));
        log(&format!("Source file: {}", p.display()));
        p
    } else {
        let yt_dlp = env.yt_dlp.ok_or_else(|| {
            "yt-dlp not found on PATH. Install yt-dlp to download URLs.".to_string()
        })?;
        emit(3.0, "Downloading audio stream...");
        log(&format!("Downloading: {}", req.source.trim()));
        let dl = download_audio(
            &yt_dlp,
            Some(&ffmpeg_bin),
            &req.source,
            &temp_dir,
            cancel,
            |pct, msg| emit(pct * 0.25, msg),
        )?;
        downloaded_temp = true;
        log(&format!("Downloaded: {}", dl.display()));
        dl
    };

    let res = (|| {
        emit(28.0, &format!("Separating stems ({})...", req.preset.id()));
        log(&format!("Running Demucs preset: {}", req.preset.label()));
        let stem_folder = separate_audio(
            &demucs_py,
            &ffmpeg_bin,
            req.preset,
            &input_audio,
            &req.output_dir,
            cancel,
            |pct, msg| emit(28.0 + pct * 0.60, msg),
        )?;

        emit(
            90.0,
            &format!("Converting stems to .{}...", req.output_format.ext()),
        );
        log(&format!(
            "Converting stems to .{}...",
            req.output_format.ext()
        ));
        let files = convert_folder(
            &ffmpeg_bin,
            &stem_folder,
            req.output_format,
            req.output_format != AudioFormat::Wav,
        )?;
        emit(100.0, &format!("Done! {} files ready.", files.len()));
        Ok((stem_folder, files))
    })();

    if downloaded_temp && !req.keep_temp && temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }

    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_respects_pre_cancel() {
        let cancel = Arc::new(AtomicBool::new(true));
        let req = ShredRequest {
            source: "nonexistent.wav".into(),
            is_local_file: true,
            output_dir: PathBuf::from("/tmp/music_shredder_out"),
            output_format: AudioFormat::Mp3,
            preset: SeparationPreset::Standard4Stem,
            keep_temp: false,
        };
        let err = run_pipeline(&req, &cancel, None).expect_err("should fail when cancelled");
        assert!(err.contains("Cancelled"));
    }
}
