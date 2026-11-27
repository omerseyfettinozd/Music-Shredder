use crate::config::SeparationPreset;
use crate::tools::{apply_no_window, prepend_path_dir};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn parse_demucs_progress(line: &str) -> Option<f32> {
    let bar_idx = line.find("%|")?;
    let prefix = &line[..bar_idx];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if digits.is_empty() {
        return None;
    }
    let val: f32 = digits.parse().ok()?;
    Some(val.clamp(0.0, 100.0))
}

pub fn build_demucs_args(preset: SeparationPreset, input: &Path, output_dir: &Path) -> Vec<String> {
    let mut args = vec![
        "-m".to_string(),
        "demucs".to_string(),
        "-n".to_string(),
        preset.model().to_string(),
        "--shifts".to_string(),
        preset.shifts().to_string(),
        "-o".to_string(),
        output_dir.to_string_lossy().into_owned(),
    ];
    if let Some(stem) = preset.two_stems() {
        args.push("--two-stems".to_string());
        args.push(stem.to_string());
    }
    args.push(input.to_string_lossy().into_owned());
    args
}

pub fn separate_audio(
    python_exe: &Path,
    ffmpeg_bin: &Path,
    preset: SeparationPreset,
    input: &Path,
    output_dir: &Path,
    cancel: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(f32, &str),
) -> Result<PathBuf, String> {
    fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create output dir: {e}"))?;

    let args = build_demucs_args(preset, input, output_dir);
    let mut cmd = Command::new(python_exe);
    cmd.args(&args).stdout(Stdio::null()).stderr(Stdio::piped());
    if let Some(ff_dir) = ffmpeg_bin.parent() {
        cmd.env("PATH", prepend_path_dir(ff_dir));
    }
    apply_no_window(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start Demucs: {e}"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Failed to capture Demucs stderr".to_string())?;
    let reader = BufReader::new(stderr);
    let mut tail_lines = Vec::new();

    for line_res in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Separation cancelled by user.".to_string());
        }
        let Ok(line) = line_res else { continue };
        let trimmed = line.trim().to_string();
        if !trimmed.is_empty() {
            if let Some(pct) = parse_demucs_progress(&trimmed) {
                on_progress(pct, &format!("Separating stems ({pct:.0}%)"));
            }
            tail_lines.push(trimmed);
            if tail_lines.len() > 8 {
                tail_lines.remove(0);
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting on Demucs: {e}"))?;
    if !status.success() {
        return Err(format!(
            "Demucs failed ({status}): {}",
            tail_lines.join(" | ")
        ));
    }

    let track_stem = input
        .file_stem()
        .ok_or_else(|| "Invalid input filename".to_string())?;
    let primary = output_dir.join(preset.model()).join(track_stem);
    let fallback = output_dir.join("htdemucs").join(track_stem);
    let stem_folder = if primary.exists() {
        primary
    } else if fallback.exists() {
        fallback
    } else {
        return Err(format!(
            "Demucs output folder not found at {}",
            primary.display()
        ));
    };

    post_process(&stem_folder, ffmpeg_bin)?;
    Ok(stem_folder)
}

pub fn post_process(stem_folder: &Path, ffmpeg_bin: &Path) -> Result<Vec<PathBuf>, String> {
    let mut created = Vec::new();
    let other = stem_folder.join("other.wav");
    let no_vocals = stem_folder.join("no_vocals.wav");
    let inst = stem_folder.join("instrumental.wav");

    if other.exists() {
        if inst.exists() {
            let _ = fs::remove_file(&inst);
        }
        fs::rename(&other, &inst).map_err(|e| format!("Failed renaming other.wav: {e}"))?;
        created.push(inst.clone());
    } else if no_vocals.exists() && !inst.exists() {
        fs::rename(&no_vocals, &inst).map_err(|e| format!("Failed renaming no_vocals.wav: {e}"))?;
        created.push(inst.clone());
    }

    let drums = stem_folder.join("drums.wav");
    let bass = stem_folder.join("bass.wav");
    let beat = stem_folder.join("beat.wav");

    if drums.exists() && bass.exists() && inst.exists() {
        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args([
            "-y",
            "-i",
            &drums.to_string_lossy(),
            "-i",
            &bass.to_string_lossy(),
            "-i",
            &inst.to_string_lossy(),
            "-filter_complex",
            "amix=inputs=3:duration=first:dropout_transition=0",
            &beat.to_string_lossy(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        apply_no_window(&mut cmd);

        let out = cmd
            .output()
            .map_err(|e| format!("Failed running ffmpeg beat mix: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Beat mix failed: {err}"));
        }
        created.push(beat);
    }

    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_demucs_tqdm_progress() {
        assert_eq!(
            parse_demucs_progress(" 42%|████▏     | 12/28 [00:05<00:06]"),
            Some(42.0)
        );
        assert_eq!(parse_demucs_progress("100%|██████████| 28/28"), Some(100.0));
        assert_eq!(parse_demucs_progress("Separating track..."), None);
    }

    #[test]
    fn builds_demucs_preset_commands() {
        let src = Path::new("/tmp/song.wav");
        let out = Path::new("/tmp/out");

        let fast = build_demucs_args(SeparationPreset::Fast2Stem, src, out);
        assert!(fast.contains(&"--two-stems".to_string()));
        assert!(fast.contains(&"vocals".to_string()));

        let high = build_demucs_args(SeparationPreset::High4Stem, src, out);
        assert!(high.contains(&"htdemucs_ft".to_string()));
        assert!(high.contains(&"2".to_string()));
    }

    #[test]
    fn post_process_renames_2stem_no_vocals() {
        let dir = std::env::temp_dir().join("music_shredder_sep_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");

        fs::write(dir.join("vocals.wav"), b"V").expect("write");
        fs::write(dir.join("no_vocals.wav"), b"NV").expect("write");

        let created = post_process(&dir, Path::new("ffmpeg")).expect("post_process");
        assert!(!dir.join("no_vocals.wav").exists());
        assert!(dir.join("instrumental.wav").exists());
        assert_eq!(created, vec![dir.join("instrumental.wav")]);

        let _ = fs::remove_dir_all(&dir);
    }
}
