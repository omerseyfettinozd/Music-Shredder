#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod converter;
mod downloader;
mod icon;
mod pipeline;
mod separator;
mod tools;

use app::MusicShredderApp;
use config::{AppConfig, AudioFormat, SeparationPreset};
use eframe::egui::{Vec2, ViewportBuilder};
use pipeline::{PipelineEvent, ShredRequest, run_pipeline};
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use tools::check_environment;

enum CliAction {
    Gui,
    Check,
    Help,
    Run(ShredRequest),
}

fn parse_cli(args: &[String]) -> Result<CliAction, String> {
    if args.is_empty() {
        return Ok(CliAction::Gui);
    }

    let mut url: Option<String> = None;
    let mut file: Option<String> = None;
    let mut output = PathBuf::from("MusicOutput");
    let mut fmt = AudioFormat::Mp3;
    let mut preset = SeparationPreset::Standard4Stem;
    let mut check = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(CliAction::Help),
            "--check" => check = true,
            "--url" => {
                i += 1;
                url = Some(args.get(i).ok_or("Missing value for --url")?.clone());
            }
            "--file" => {
                i += 1;
                file = Some(args.get(i).ok_or("Missing value for --file")?.clone());
            }
            "-o" | "--output" => {
                i += 1;
                let val = args.get(i).ok_or("Missing value for --output")?;
                output = PathBuf::from(val);
            }
            "-f" | "--format" => {
                i += 1;
                let val = args.get(i).ok_or("Missing value for --format")?;
                fmt = AudioFormat::parse(val).ok_or_else(|| format!("Invalid format: {val}"))?;
            }
            "-p" | "--preset" => {
                i += 1;
                let val = args.get(i).ok_or("Missing value for --preset")?;
                preset =
                    SeparationPreset::parse(val).ok_or_else(|| format!("Invalid preset: {val}"))?;
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }

    if check {
        return Ok(CliAction::Check);
    }

    match (url, file) {
        (Some(_), Some(_)) => Err("Use either --url or --file, not both.".to_string()),
        (Some(u), None) => Ok(CliAction::Run(ShredRequest {
            source: u,
            is_local_file: false,
            output_dir: output,
            output_format: fmt,
            preset,
            keep_temp: false,
        })),
        (None, Some(f)) => Ok(CliAction::Run(ShredRequest {
            source: f,
            is_local_file: true,
            output_dir: output,
            output_format: fmt,
            preset,
            keep_temp: false,
        })),
        (None, None) => Ok(CliAction::Gui),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let action = match parse_cli(&args) {
        Ok(a) => a,
        Err(err) => {
            eprintln!("Error: {err}\nRun with --help for usage.");
            process::exit(2);
        }
    };

    match action {
        CliAction::Help => {
            println!(
                "Music Shredder v{}\n\n\
                Usage:\n  \
                music-shredder                          Launch GUI\n  \
                music-shredder --check                  Check FFmpeg, yt-dlp, and Demucs\n  \
                music-shredder --file <PATH> [OPTIONS]  Separate a local audio file\n  \
                music-shredder --url <URL> [OPTIONS]    Download and separate from URL\n\n\
                Options:\n  \
                -o, --output <DIR>      Output folder (default: MusicOutput)\n  \
                -f, --format <FMT>      mp3 | wav | flac | m4a | ogg (default: mp3)\n  \
                -p, --preset <PRESET>   fast_2stem | standard_4stem | high_4stem",
                env!("CARGO_PKG_VERSION")
            );
        }
        CliAction::Check => {
            let status = check_environment();
            println!(
                "FFmpeg: {}",
                status
                    .ffmpeg
                    .as_ref()
                    .map_or_else(|| "missing".into(), |p| p.display().to_string())
            );
            println!(
                "FFprobe: {}",
                status
                    .ffprobe
                    .as_ref()
                    .map_or_else(|| "missing".into(), |p| p.display().to_string())
            );
            println!(
                "yt-dlp: {}",
                status
                    .yt_dlp
                    .as_ref()
                    .map_or_else(|| "missing".into(), |p| p.display().to_string())
            );
            println!(
                "Demucs: {}",
                status
                    .demucs_python
                    .as_ref()
                    .map_or_else(|| "missing".into(), |p| p.display().to_string())
            );
            if !status.is_ready_for_local() {
                process::exit(1);
            }
        }
        CliAction::Run(req) => {
            let cancel = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::channel();
            let handle = std::thread::spawn(move || run_pipeline(&req, &cancel, Some(&tx)));
            while let Ok(ev) = rx.recv() {
                match ev {
                    PipelineEvent::Progress(pct, msg) => println!("[{pct:5.1}%] {msg}"),
                    PipelineEvent::Log(msg) => println!("{msg}"),
                    PipelineEvent::Done(_, _)
                    | PipelineEvent::Error(_)
                    | PipelineEvent::SetupComplete(_) => {}
                }
            }
            match handle.join() {
                Ok(Ok((folder, _))) => println!("Done! Output folder: {}", folder.display()),
                Ok(Err(err)) => {
                    eprintln!("Error: {err}");
                    process::exit(1);
                }
                Err(_) => process::exit(1),
            }
        }
        CliAction::Gui => {
            let config = AppConfig::load();
            let options = eframe::NativeOptions {
                viewport: ViewportBuilder::default()
                    .with_title("Music Shredder")
                    .with_inner_size(Vec2::new(780.0, 630.0))
                    .with_min_inner_size(Vec2::new(700.0, 560.0))
                    .with_icon(Arc::new(icon::generate_window_icon())),
                ..Default::default()
            };
            if let Err(err) = eframe::run_native(
                "Music Shredder",
                options,
                Box::new(move |_cc| Ok(Box::new(MusicShredderApp::new(config)))),
            ) {
                eprintln!("GUI error: {err}");
                process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_file_and_options() {
        let args = vec![
            "--file".into(),
            "track.wav".into(),
            "-f".into(),
            "flac".into(),
            "-p".into(),
            "high_4stem".into(),
            "-o".into(),
            "/tmp/out".into(),
        ];
        let CliAction::Run(req) = parse_cli(&args).expect("parse") else {
            panic!("expected Run");
        };
        assert!(req.is_local_file);
        assert_eq!(req.source, "track.wav");
        assert_eq!(req.output_format, AudioFormat::Flac);
        assert_eq!(req.preset, SeparationPreset::High4Stem);
        assert_eq!(req.output_dir, PathBuf::from("/tmp/out"));
    }

    #[test]
    fn cli_rejects_url_and_file_together() {
        let args = vec![
            "--url".into(),
            "https://youtu.be/x".into(),
            "--file".into(),
            "a.wav".into(),
        ];
        assert!(parse_cli(&args).is_err());
    }
}
