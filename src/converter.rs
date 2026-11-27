use crate::config::AudioFormat;
use crate::tools::apply_no_window;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const AUDIO_EXTS: [&str; 5] = ["wav", "mp3", "flac", "m4a", "ogg"];

pub fn build_convert_args(input: &Path, output: &Path, fmt: AudioFormat) -> Vec<String> {
    let mut args = vec![
        "-y".to_string(),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
    ];
    match fmt {
        AudioFormat::Mp3 => args.extend([
            "-codec:a".into(),
            "libmp3lame".into(),
            "-q:a".into(),
            "2".into(),
        ]),
        AudioFormat::M4a => args.extend([
            "-codec:a".into(),
            "aac".into(),
            "-b:a".into(),
            "256k".into(),
        ]),
        AudioFormat::Ogg => args.extend([
            "-codec:a".into(),
            "libvorbis".into(),
            "-q:a".into(),
            "6".into(),
        ]),
        AudioFormat::Flac => args.extend(["-codec:a".into(), "flac".into()]),
        AudioFormat::Wav => {}
    }
    args.push(output.to_string_lossy().into_owned());
    args
}

pub fn convert_file(
    ffmpeg_bin: &Path,
    input: &Path,
    fmt: AudioFormat,
    output_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    let dest_dir = output_dir.unwrap_or_else(|| input.parent().unwrap_or_else(|| Path::new(".")));
    fs::create_dir_all(dest_dir).map_err(|e| format!("Failed to create output dir: {e}"))?;

    let stem = input
        .file_stem()
        .ok_or_else(|| format!("Invalid input filename: {}", input.display()))?;
    let dest = dest_dir.join(format!("{}.{}", stem.to_string_lossy(), fmt.ext()));

    if input == dest {
        return Ok(dest);
    }

    if input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(fmt.ext()))
    {
        fs::copy(input, &dest).map_err(|e| format!("Failed copying audio: {e}"))?;
        return Ok(dest);
    }

    let args = build_convert_args(input, &dest, fmt);
    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(&args).stdout(Stdio::null()).stderr(Stdio::piped());
    apply_no_window(&mut cmd);

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run ffmpeg: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("FFmpeg conversion failed: {err}"));
    }
    Ok(dest)
}

pub fn convert_folder(
    ffmpeg_bin: &Path,
    folder: &Path,
    fmt: AudioFormat,
    remove_source_wav: bool,
) -> Result<Vec<PathBuf>, String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|e| format!("Failed to read stem folder: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| AUDIO_EXTS.iter().any(|a| a.eq_ignore_ascii_case(ext)))
        })
        .collect();
    entries.sort();

    let mut outputs = Vec::with_capacity(entries.len());
    for entry in entries {
        let converted = convert_file(ffmpeg_bin, &entry, fmt, Some(folder))?;
        outputs.push(converted);
        if remove_source_wav
            && fmt != AudioFormat::Wav
            && entry
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
        {
            let _ = fs::remove_file(&entry);
        }
    }
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ffmpeg_args_for_mp3_and_flac() {
        let src = Path::new("/tmp/vocals.wav");
        let dst = Path::new("/tmp/vocals.mp3");
        let args = build_convert_args(src, dst, AudioFormat::Mp3);
        assert!(args.contains(&"libmp3lame".to_string()));
        assert_eq!(args.last().map(String::as_str), Some("/tmp/vocals.mp3"));

        let flac_args = build_convert_args(src, Path::new("/tmp/vocals.flac"), AudioFormat::Flac);
        assert!(flac_args.contains(&"flac".to_string()));
    }

    #[test]
    fn convert_same_format_copies_without_ffmpeg() {
        let base = std::env::temp_dir().join("music_shredder_conv_test");
        let src_dir = base.join("src");
        let out_dir = base.join("out");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&src_dir).expect("mkdir");

        let src = src_dir.join("drums.wav");
        fs::write(&src, b"WAVDATA").expect("write");

        let res = convert_file(
            Path::new("/nonexistent/ffmpeg"),
            &src,
            AudioFormat::Wav,
            Some(&out_dir),
        )
        .expect("should copy directly");
        assert_eq!(res, out_dir.join("drums.wav"));
        assert_eq!(fs::read(&res).expect("read"), b"WAVDATA");

        let _ = fs::remove_dir_all(&base);
    }
}
