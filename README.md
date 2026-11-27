<div align="center">

<img src="assets/logo.svg" alt="Music Shredder Logo" width="88" height="88" />

# Music Shredder

**Cross-platform AI audio stem separator & format converter written in Rust.**  
*Windows ve Linux için Rust (`eframe`/`egui`) ile yazılmış, tek tıkla açılan yapay zeka destekli ses ayrıştırıcı ve format dönüştürücü.*

[![Release](https://img.shields.io/github/v/release/omerseyfettinozd/Music-Shredder?style=for-the-badge&color=38E0D2&label=Release)](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/omerseyfettinozd/Music-Shredder/ci.yml?style=for-the-badge&label=CI)](https://github.com/omerseyfettinozd/Music-Shredder/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-FAB248?style=for-the-badge)](#download--indir)
[![Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20egui-0EA5E9?style=for-the-badge)](#project-structure--proje-yapısı)
[![License](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](#license)

</div>

---

## Download (One-Click) / Tek Tıkla İndir

Standalone native executable for **Windows** and **Linux** — no Python GUI runtime or `tkinter` needed. Download from **[GitHub Releases](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest)**:

| Platform | Binary / Dosya | Usage / Kullanım |
|---|---|---|
| **Windows (x64)** | [`music-shredder-windows-x86_64.exe`](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest/download/music-shredder-windows-x86_64.exe) | Double-click to open (no console window) · *Çift tıklayıp açın* |
| **Linux (x64)** | [`music-shredder-linux-x86_64`](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest/download/music-shredder-linux-x86_64) | `chmod +x music-shredder-linux-x86_64 && ./music-shredder-linux-x86_64` |
| **Archives** | `.zip` / `.tar.gz` + `SHA256SUMS.txt` | Available on the [Releases page](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest) |

### Runtime Tools Required on System / Sistemde Gereken Araçlar
Music Shredder orchestrates external audio engines when processing tracks and displays live status badges in the UI:
- **FFmpeg** (`ffmpeg` on `PATH`) — format conversion & `beat.wav` mixing
- **Demucs** (`pip install demucs`) — AI stem separation
- **yt-dlp** (`yt-dlp` on `PATH`, optional) — required only for YouTube/URL downloads

---

## Features / Özellikler

- **Native Rust GUI (`eframe`/`egui`):** Fast, zero-runtime-dependency dark studio UI with native file/folder picker (`rfd`), live status pills, progress bar, cancel button, and live log console.
- **URL & Local File Support:** Paste a YouTube/audio URL or pick a local audio/video file (`.mp3`, `.wav`, `.flac`, `.m4a`, `.ogg`, `.mp4`, `.mkv`).
- **3 Separation Presets:**
  - `fast_2stem` — Fast 2-stem split (`vocals` + `instrumental`)
  - `standard_4stem` — Balanced 4-stem split (`htdemucs`)
  - `high_4stem` — High quality (`htdemucs_ft --shifts 2`)
- **Automatic Beat Mix:** Renames `other.wav` → `instrumental.wav` and mixes `drums + bass + instrumental` into `beat.wav`.
- **Multi-Format Export:** Convert stems to `mp3`, `wav`, `flac`, `m4a`, or `ogg`.
- **Dual Mode (GUI + CLI):** Launch without arguments for GUI, or pass `--url` / `--file` / `--check` for automation.

---

## CLI Usage / Komut Satırı Kullanımı

```bash
# Check FFmpeg, yt-dlp, and Demucs availability
music-shredder --check

# Separate a local file into high-quality MP3 stems
music-shredder --file song.mp3 --preset high_4stem --format mp3 -o ./MusicOutput

# Download & separate from YouTube
music-shredder --url "https://www.youtube.com/watch?v=..." --preset fast_2stem --format wav
```

---

## Build & Automated Tests / Derleme ve Otomatik Testler

```bash
git clone https://github.com/omerseyfettinozd/Music-Shredder.git
cd Music-Shredder

cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Cross-compile for Windows from Linux:

```bash
cargo build --release --target x86_64-pc-windows-gnu
```

---

## Project Structure / Proje Yapısı

```text
Music-Shredder/
├── Cargo.toml
├── build.rs                  # Windows .exe icon & metadata embedding
├── assets/
│   ├── icon.ico              # Multi-size application icon
│   └── logo.svg              # Vector logo
├── src/
│   ├── main.rs               # GUI + CLI entrypoint & windows_subsystem
│   ├── app.rs                # egui studio UI, file picker, progress & logs
│   ├── pipeline.rs           # Background worker & cancellation orchestration
│   ├── downloader.rs         # yt-dlp runner & progress parser
│   ├── separator.rs          # Demucs runner, tqdm parser & beat mixer
│   ├── converter.rs          # FFmpeg multi-format stem converter
│   ├── tools.rs              # Cross-platform binary & environment detection
│   ├── config.rs             # Persistent JSON user settings
│   └── icon.rs               # Runtime RGBA window icon generator
└── .github/workflows/        # Automated CI & cross-platform GitHub Releases
```

## License

MIT
