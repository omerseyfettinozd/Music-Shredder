#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod converter;
mod downloader;
mod engine;
mod icon;
mod pipeline;
mod player;
mod theme;
mod tools;
mod waveform;

use app::MusicShredderApp;
use config::{AppConfig, AudioFormat, Quality, StemSet};
use eframe::egui::{Vec2, ViewportBuilder};
use pipeline::{JobUpdate, ShredRequest, run_pipeline};
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Debug)]
enum CliAction {
    Gui(Vec<String>),
    Check,
    Install,
    Help,
    Run(Vec<ShredRequest>),
}

fn take(args: &[String], i: &mut usize, name: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("Missing value for {name}"))
}

fn parse_cli(args: &[String]) -> Result<CliAction, String> {
    if args.is_empty() {
        return Ok(CliAction::Gui(Vec::new()));
    }
    let defaults = AppConfig::default();
    let mut sources: Vec<String> = Vec::new();
    let mut output = PathBuf::from(defaults.output_dir);
    let mut fmt = AudioFormat::Flac;
    let mut quality = Quality::High;
    let mut stems = StemSet::Four;
    let mut keep_temp = false;
    let mut gui = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(CliAction::Help),
            "--check" => return Ok(CliAction::Check),
            "--install-engine" => return Ok(CliAction::Install),
            "--keep-temp" => keep_temp = true,
            "--gui" => gui = true,
            "--url" | "--file" | "-i" | "--input" => sources.push(take(args, &mut i, "--input")?),
            "-o" | "--output" => output = PathBuf::from(take(args, &mut i, "--output")?),
            "-f" | "--format" => {
                let v = take(args, &mut i, "--format")?;
                fmt = AudioFormat::parse(&v).ok_or_else(|| format!("Invalid format: {v}"))?;
            }
            "-q" | "--quality" => {
                let v = take(args, &mut i, "--quality")?;
                quality = Quality::parse(&v).ok_or_else(|| format!("Invalid quality: {v}"))?;
            }
            "-s" | "--stems" => {
                let v = take(args, &mut i, "--stems")?;
                stems = StemSet::parse(&v).ok_or_else(|| format!("Invalid stem count: {v}"))?;
            }
            // v2 compatibility
            "-p" | "--preset" => {
                let v = take(args, &mut i, "--preset")?;
                (quality, stems) = match v.as_str() {
                    "fast_2stem" => (Quality::Fast, StemSet::Two),
                    "standard_4stem" => (Quality::Fast, StemSet::Four),
                    "high_4stem" => (Quality::High, StemSet::Four),
                    _ => return Err(format!("Invalid preset: {v}")),
                };
            }
            other if !other.starts_with('-') => sources.push(other.to_string()),
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }

    if sources.is_empty() || gui {
        return Ok(CliAction::Gui(sources));
    }
    Ok(CliAction::Run(
        sources
            .into_iter()
            .map(|source| ShredRequest {
                source,
                output_dir: output.clone(),
                output_format: fmt,
                quality,
                stems,
                keep_temp,
            })
            .collect(),
    ))
}

const HELP: &str = "Usage:
  music-shredder                              Launch the GUI
  music-shredder <FILE|URL>... [OPTIONS]      Separate files or links (batch)
  music-shredder --check                      Show FFmpeg, yt-dlp and AI engine status
  music-shredder --install-engine             Install the AI engine (Python venv + models)

Options:
  -q, --quality <fast|high|ultra>   Separation quality (default: high)
  -s, --stems <2|4|6>               Stem set (default: 4)
  -f, --format <flac|wav|mp3|m4a|ogg>  Export format (default: flac)
  -o, --output <DIR>                Output folder (default: ~/Music/MusicShredder)
      --keep-temp                   Keep intermediate files
      --gui                         Open the given files/links in the GUI queue";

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
        CliAction::Help => println!("Music Shredder v{}\n\n{HELP}", env!("CARGO_PKG_VERSION")),
        CliAction::Check => {
            let show = |name: &str, p: Option<PathBuf>| {
                println!(
                    "{name:<8} {}",
                    p.map_or_else(|| "missing".into(), |p| p.display().to_string())
                )
            };
            show("FFmpeg", tools::find_binary("ffmpeg"));
            show("yt-dlp", tools::find_binary("yt-dlp"));
            let info = engine::probe();
            if info.ready {
                println!(
                    "Engine   ready · {} {}",
                    info.device,
                    if info.cuda { "(CUDA)" } else { "(CPU)" }
                );
            } else {
                println!(
                    "Engine   {}",
                    info.error.unwrap_or_else(|| "missing".into())
                );
                process::exit(1);
            }
        }
        CliAction::Install => match engine::install(|l| println!("{l}")) {
            Ok(_) => println!("Engine installed."),
            Err(e) => {
                eprintln!("Install failed: {e}");
                process::exit(1);
            }
        },
        CliAction::Run(reqs) => {
            let cancel = Arc::new(AtomicBool::new(false));
            let mut failed = 0;
            for req in reqs {
                println!("── {}", req.display_name());
                let mut last = -1;
                let res = run_pipeline(&req, &cancel, |u| match u {
                    JobUpdate::Progress { overall, stage } => {
                        let pct = (overall * 100.0) as i32;
                        if pct != last {
                            last = pct;
                            println!("[{pct:3}%] {stage}");
                        }
                    }
                    JobUpdate::Log(l) => println!("      {l}"),
                    JobUpdate::Title(_) => {}
                });
                match res {
                    Ok(r) => {
                        println!("Done → {}", r.folder.display());
                        for s in r.stems {
                            println!("  {}", s.path.display());
                        }
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        failed += 1;
                    }
                }
            }
            if failed > 0 {
                process::exit(1);
            }
        }
        CliAction::Gui(initial) => {
            let config = AppConfig::load();
            let options = eframe::NativeOptions {
                viewport: ViewportBuilder::default()
                    .with_title("Music Shredder")
                    .with_app_id("music-shredder")
                    .with_inner_size(Vec2::new(1180.0, 760.0))
                    .with_min_inner_size(Vec2::new(940.0, 620.0))
                    .with_drag_and_drop(true)
                    .with_icon(Arc::new(icon::generate_window_icon())),
                ..Default::default()
            };
            if let Err(err) = eframe::run_native(
                "Music Shredder",
                options,
                Box::new(move |cc| Ok(Box::new(MusicShredderApp::new(cc, config, initial)))),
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
    fn cli_parses_batch_and_options() {
        let args: Vec<String> = [
            "a.wav",
            "--url",
            "https://youtu.be/x",
            "-q",
            "ultra",
            "-s",
            "6",
            "-f",
            "wav",
            "-o",
            "/tmp/out",
        ]
        .map(String::from)
        .to_vec();
        let CliAction::Run(reqs) = parse_cli(&args).expect("parse") else {
            panic!("expected Run");
        };
        assert_eq!(reqs.len(), 2);
        assert!(reqs[1].is_url());
        assert_eq!(reqs[0].quality, Quality::Ultra);
        assert_eq!(reqs[0].stems, StemSet::Six);
        assert_eq!(reqs[0].output_format, AudioFormat::Wav);
        assert_eq!(reqs[0].output_dir, PathBuf::from("/tmp/out"));
    }

    #[test]
    fn cli_keeps_v2_presets_and_rejects_junk() {
        let args: Vec<String> = ["--file", "a.wav", "-p", "fast_2stem"]
            .map(String::from)
            .to_vec();
        let CliAction::Run(reqs) = parse_cli(&args).expect("parse") else {
            panic!("expected Run");
        };
        assert_eq!(reqs[0].stems, StemSet::Two);
        assert!(parse_cli(&["--bogus".to_string()]).is_err());
        assert!(matches!(parse_cli(&[]), Ok(CliAction::Gui(v)) if v.is_empty()));
        let gui: Vec<String> = ["--gui", "a.wav"].map(String::from).to_vec();
        assert!(matches!(parse_cli(&gui), Ok(CliAction::Gui(v)) if v.len() == 1));
    }
}
