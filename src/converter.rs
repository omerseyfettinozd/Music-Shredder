use crate::config::AudioFormat;
use crate::tools::apply_no_window;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Encoder settings for stem export. Stems arrive as 32-bit float WAV, so the
/// lossless targets keep 24-bit depth and the lossy ones use top-tier bitrates.
pub fn encoder_args(fmt: AudioFormat) -> Vec<&'static str> {
    match fmt {
        AudioFormat::Wav => vec!["-c:a", "pcm_s24le"],
        AudioFormat::Flac => vec![
            "-c:a",
            "flac",
            "-sample_fmt",
            "s32",
            "-bits_per_raw_sample",
            "24",
            "-compression_level",
            "8",
        ],
        AudioFormat::Mp3 => vec!["-c:a", "libmp3lame", "-b:a", "320k", "-joint_stereo", "1"],
        AudioFormat::M4a => vec!["-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"],
        AudioFormat::Ogg => vec!["-c:a", "libvorbis", "-q:a", "8"],
    }
}

pub fn build_convert_args(input: &Path, output: &Path, fmt: AudioFormat) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        input.to_string_lossy().into_owned(),
        "-map_metadata".into(),
        "-1".into(),
    ];
    args.extend(encoder_args(fmt).into_iter().map(String::from));
    args.push(output.to_string_lossy().into_owned());
    args
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String]) -> Result<(), String> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(args).stdout(Stdio::null()).stderr(Stdio::piped());
    apply_no_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run ffmpeg: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "FFmpeg failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Decode any input (video too) into 44.1 kHz stereo 32-bit float WAV, the
/// engine's native format, so no precision is lost before separation.
pub fn prepare_source(ffmpeg: &Path, input: &Path, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        input.to_string_lossy().into_owned(),
        "-vn".into(),
        "-ac".into(),
        "2".into(),
        "-ar".into(),
        "44100".into(),
        "-af".into(),
        "aresample=resampler=soxr:precision=28".into(),
        "-c:a".into(),
        "pcm_f32le".into(),
        dest.to_string_lossy().into_owned(),
    ];
    match run_ffmpeg(ffmpeg, &args) {
        Ok(()) => Ok(()),
        Err(_) => {
            // Some ffmpeg builds lack soxr; fall back to the default resampler.
            let plain: Vec<String> = args
                .iter()
                .filter(|a| *a != "-af" && !a.starts_with("aresample"))
                .cloned()
                .collect();
            run_ffmpeg(ffmpeg, &plain)
        }
    }
}

/// Export one stem wav into `fmt`; removes the float wav afterwards unless the
/// target is wav itself (then it is re-encoded to 24-bit in place).
pub fn export_stem(ffmpeg: &Path, wav: &Path, fmt: AudioFormat) -> Result<PathBuf, String> {
    let dest = wav.with_extension(fmt.ext());
    if fmt == AudioFormat::Wav {
        let tmp = wav.with_extension("tmp.wav");
        run_ffmpeg(ffmpeg, &build_convert_args(wav, &tmp, fmt))?;
        fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        return Ok(dest);
    }
    run_ffmpeg(ffmpeg, &build_convert_args(wav, &dest, fmt))?;
    let _ = fs::remove_file(wav);
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_settings_are_high_quality() {
        let mp3 = build_convert_args(
            Path::new("/t/vocals.wav"),
            Path::new("/t/vocals.mp3"),
            AudioFormat::Mp3,
        );
        assert!(mp3.contains(&"320k".to_string()));
        assert_eq!(mp3.last().map(String::as_str), Some("/t/vocals.mp3"));
        assert!(encoder_args(AudioFormat::Flac).contains(&"24"));
        assert!(encoder_args(AudioFormat::Wav).contains(&"pcm_s24le"));
    }
}
