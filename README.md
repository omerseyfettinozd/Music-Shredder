<div align="center">

<img src="assets/logo.svg" alt="Music Shredder Logo" width="88" height="88" />

# Music Shredder

**Studio-grade AI stem separator (RoFormer + Demucs) with a native Rust app.**  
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

### Runtime Tools Required / Sistemde Gereken Araçlar
- **FFmpeg** (`ffmpeg` on `PATH`) — decoding & export
- **Python 3.10+** — only for the one-click AI engine install (isolated venv, nothing touches your system Python)
- **yt-dlp** (optional) — YouTube / SoundCloud links
- **NVIDIA GPU** recommended (CUDA is used automatically; CPU works but is slow)

Click **Install AI engine** in the app (or run `music-shredder --install-engine`). Models (up to ~3.5 GB for all modes) download on first use into the app data folder and are reused.

---

## What's new in v3 / v3'te neler var

| | v2 | v3 |
|---|---|---|
| Vocal model | Demucs htdemucs / htdemucs_ft | **Mel-Band / BS-RoFormer** (UVR community SOTA) |
| Instruments | Demucs on full mix | Demucs on the RoFormer instrumental (cleaner drums/bass) |
| Instrumental | `drums+bass+other` remixed via `amix` (−9.5 dB quieter, re-encoded) | `mix − vocals` — sums back to the original exactly |
| Internal format | 16-bit WAV | 32-bit float end to end, shared anti-clip gain |
| Export | MP3 VBR ~190k, 16-bit | 24-bit FLAC/WAV, 320 kbps MP3/AAC |
| Stems | 2 / 4 | 2 / 4 / **6** (guitar, piano) |
| Workflow | One song at a time | Drag & drop **batch queue**, links |
| Review | Open folder | **Built-in mixer**: waveforms, solo/mute, per-stem volume, seek |

## Features / Özellikler

- **Quality tiers**
  - `fast` — BS-RoFormer (viperx 1297) + htdemucs
  - `high` — Mel-Band RoFormer (Kim) + htdemucs_ft *(default)*
  - `ultra` — Mel-Band + BS-RoFormer vocal ensemble + htdemucs_ft with 2 shifts
- **Stem sets:** 2 (vocals, instrumental), 4 (+ drums, bass, other), 6 (+ guitar, piano)
- **Lossless chain:** sources are decoded to 44.1 kHz 32-bit float (soxr resampler), separated in float, then encoded once.
- **Native app:** Rust + egui, starts instantly; the Python engine runs as a separate process and can be cancelled at any moment.
- **CLI** for scripts and batch jobs.

---

## CLI Usage / Komut Satırı Kullanımı

```bash
music-shredder --check                       # FFmpeg, yt-dlp, engine + GPU status
music-shredder --install-engine              # one-time engine setup

# One or many files / links
music-shredder song.flac other.mp3 -q ultra -s 4 -f flac -o ./Stems
music-shredder "https://www.youtube.com/watch?v=..." -q high -s 2 -f wav
```

Options: `-q fast|high|ultra`, `-s 2|4|6`, `-f flac|wav|mp3|m4a|ogg`, `-o DIR`, `--keep-temp`. The v2 `--preset` flag still works.

---

## Build & Tests / Derleme ve Testler

```bash
git clone https://github.com/omerseyfettinozd/Music-Shredder.git
cd Music-Shredder
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Linux build needs ALSA headers (`libasound2-dev` / `alsa-lib`) for playback.

---

## Project Structure / Proje Yapısı

```text
Music-Shredder/
├── engine/worker.py      # Python separation engine (embedded into the binary)
├── src/
│   ├── main.rs           # GUI + CLI entrypoint
│   ├── app.rs            # egui UI: queue, settings, mixer
│   ├── theme.rs          # design tokens + shared widgets
│   ├── engine.rs         # venv install, self-check, JSON-lines bridge to worker.py
│   ├── pipeline.rs       # download → decode → separate → export job
│   ├── player.rs         # sample-locked multi-stem player (rodio)
│   ├── waveform.rs       # waveform peaks
│   ├── converter.rs      # FFmpeg decode / high-quality export
│   ├── downloader.rs     # yt-dlp runner
│   ├── tools.rs          # binary discovery, paths
│   ├── config.rs         # persistent settings
│   └── icon.rs           # window icon
└── .github/workflows/    # CI + releases
```

Credits: separation runs on [python-audio-separator](https://github.com/nomadkaraoke/python-audio-separator) with models from the UVR community (Kimberley Jensen, viperx, unwa) and [Demucs](https://github.com/facebookresearch/demucs).

## License

MIT
