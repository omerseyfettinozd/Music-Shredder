use crate::tools::apply_no_window;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn is_valid_url(raw: &str) -> bool {
    let s = raw.trim();
    if let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
    {
        !rest.is_empty() && !rest.starts_with('/') && !rest.contains(char::is_whitespace)
    } else {
        false
    }
}

pub fn parse_yt_dlp_progress(line: &str) -> Option<f32> {
    let idx = line.find("[download]")?;
    let tail = &line[idx + "[download]".len()..];
    let pct_idx = tail.find('%')?;
    let num_str = tail[..pct_idx].split_whitespace().last()?;
    let val: f32 = num_str.parse().ok()?;
    Some(val.clamp(0.0, 100.0))
}

pub fn build_yt_dlp_args(url: &str, output_dir: &Path, ffmpeg_path: Option<&Path>) -> Vec<String> {
    let template = output_dir.join("%(title)s.%(ext)s");
    let mut args = vec![
        "--no-playlist".to_string(),
        "--newline".to_string(),
        "-f".to_string(),
        "bestaudio/best".to_string(),
        "-x".to_string(),
        "--audio-format".to_string(),
        "wav".to_string(),
        "-o".to_string(),
        template.to_string_lossy().into_owned(),
        "--print".to_string(),
        "after_move:filepath".to_string(),
    ];
    if let Some(ff) = ffmpeg_path
        && let Some(parent) = ff.parent()
    {
        args.push("--ffmpeg-location".to_string());
        args.push(parent.to_string_lossy().into_owned());
    }
    args.push(url.trim().to_string());
    args
}

pub fn download_audio(
    yt_dlp_bin: &Path,
    ffmpeg_path: Option<&Path>,
    url: &str,
    output_dir: &Path,
    cancel: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(f32, &str),
) -> Result<PathBuf, String> {
    if !is_valid_url(url) {
        return Err(format!("Invalid URL: {url}"));
    }
    fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create temp dir: {e}"))?;

    let args = build_yt_dlp_args(url, output_dir, ffmpeg_path);
    let mut cmd = Command::new(yt_dlp_bin);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_no_window(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture yt-dlp stdout".to_string())?;
    let reader = BufReader::new(stdout);
    let mut final_path: Option<PathBuf> = None;

    for line_res in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Download cancelled by user.".to_string());
        }
        let Ok(line) = line_res else { continue };
        let trimmed = line.trim();
        if let Some(pct) = parse_yt_dlp_progress(trimmed) {
            on_progress(pct, &format!("Downloading audio ({pct:.0}%)"));
        } else if !trimmed.is_empty() && !trimmed.starts_with('[') {
            let p = PathBuf::from(trimmed);
            if p.exists() {
                final_path = Some(p);
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting on yt-dlp: {e}"))?;
    if !status.success() {
        return Err(format!("yt-dlp exited with status {status}"));
    }

    if let Some(p) = final_path {
        return Ok(p);
    }

    // Fallback: pick newest .wav in output_dir
    find_newest_wav(output_dir)
        .ok_or_else(|| "yt-dlp finished but downloaded WAV file was not found.".to_string())
}

fn find_newest_wav(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"))
            && let Ok(meta) = entry.metadata()
            && let Ok(mtime) = meta.modified()
            && best.as_ref().is_none_or(|(t, _)| mtime > *t)
        {
            best = Some((mtime, p));
        }
    }
    best.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_urls() {
        assert!(is_valid_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_valid_url("http://youtu.be/abc123"));
        assert!(!is_valid_url("ftp://example.com/song.mp3"));
        assert!(!is_valid_url("not a url"));
        assert!(!is_valid_url("https://"));
    }

    #[test]
    fn parses_yt_dlp_progress_lines() {
        assert_eq!(
            parse_yt_dlp_progress("[download]  45.2% of   3.14MiB at  1.20MiB/s ETA 00:01"),
            Some(45.2)
        );
        assert_eq!(
            parse_yt_dlp_progress("[download] 100% of 3.14MiB"),
            Some(100.0)
        );
        assert_eq!(
            parse_yt_dlp_progress("[ExtractAudio] Destination: a.wav"),
            None
        );
    }

    #[test]
    fn builds_yt_dlp_args_with_ffmpeg() {
        let args = build_yt_dlp_args(
            "https://youtu.be/test",
            Path::new("/tmp/dl"),
            Some(Path::new("/usr/bin/ffmpeg")),
        );
        assert!(args.contains(&"--audio-format".to_string()));
        assert!(args.contains(&"wav".to_string()));
        assert!(args.contains(&"--ffmpeg-location".to_string()));
        assert!(args.contains(&"/usr/bin".to_string()));
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://youtu.be/test")
        );
    }
}
