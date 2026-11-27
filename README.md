<div align="center">

<img src="assets/logo.svg" alt="Music Shredder" width="88" height="88" />

# Music Shredder

**Split any song into studio-quality stems — vocals, instrumental, drums, bass and more.**
*Herhangi bir şarkıyı stüdyo kalitesinde parçalara ayırın: vokal, enstrümantal, davul, bas ve fazlası.*

[![Release](https://img.shields.io/github/v/release/omerseyfettinozd/Music-Shredder?style=for-the-badge&color=FF7A45&label=Download)](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/omerseyfettinozd/Music-Shredder/ci.yml?style=for-the-badge&label=CI)](https://github.com/omerseyfettinozd/Music-Shredder/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Windows%20%7C%20Linux-x64-555?style=for-the-badge)](#-download--i̇ndir)
[![License](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](#license)

<img src="docs/screenshot.png" alt="Music Shredder: queue and stem mixer" width="900" />

</div>

---

## ⬇ Download / İndir

| Platform | File / Dosya | |
|---|---|---|
| **Windows 10/11 (x64)** | [**music-shredder-windows-x86_64.exe**](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest/download/music-shredder-windows-x86_64.exe) | Double-click / Çift tıklayın |
| **Linux (x64)** | [**music-shredder-linux-x86_64**](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest/download/music-shredder-linux-x86_64) | `chmod +x` then run / sonra çalıştırın |

`.zip` / `.tar.gz` archives and `SHA256SUMS.txt` are on the [Releases page](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest).

### First start — 3 steps / İlk açılış — 3 adım

1. **Install the helpers once / Yardımcıları bir kez kurun**

   | | Windows (PowerShell) | Arch / CachyOS | Ubuntu / Debian |
   |---|---|---|---|
   | FFmpeg *(required)* | `winget install Gyan.FFmpeg` | `sudo pacman -S ffmpeg` | `sudo apt install ffmpeg` |
   | Python 3.10+ *(required)* | `winget install Python.Python.3.12` | `sudo pacman -S python` | `sudo apt install python3 python3-venv` |
   | yt-dlp *(links only)* | `winget install yt-dlp.yt-dlp` | `sudo pacman -S yt-dlp` | `pipx install yt-dlp` |

2. **Open Music Shredder and click `Install AI engine`** (top right). It builds a private Python environment and downloads the AI models on first use (up to ~3.5 GB). Nothing touches your system Python.
   *Uygulamayı açıp sağ üstteki `Install AI engine` düğmesine basın. Kendi Python ortamını kurar, modelleri ilk kullanımda indirir.*

3. **Drop songs or videos on the window, or paste a YouTube / SoundCloud link.** Stems are saved to `Music/MusicShredder/<song>/`.
   *Şarkıları pencereye sürükleyin ya da link yapıştırın.*

> **NVIDIA GPU recommended.** CUDA is used automatically. On an RTX 5070 Laptop GPU a 4-minute song takes about 2½ minutes in *High* and about 12 minutes in *Ultra*. CPU works, but is many times slower.
>
> **Windows SmartScreen** may warn because the app is not code-signed: *More info → Run anyway*.

---

## ✨ Features / Özellikler

- **State-of-the-art separation** — vocals come from **Mel-Band / BS-RoFormer** models (the UVR community's best), instruments from **Demucs v4**.
- **Three quality modes**

  | Mode | Models | Speed* | When |
  |---|---|---|---|
  | **Fast** | BS-RoFormer + htdemucs | fastest | quick previews |
  | **High** *(default)* | Mel-Band RoFormer + htdemucs_ft | ~0.6× song length | everyday use |
  | **Ultra** | Mel-Band + BS-RoFormer ensemble + htdemucs_ft ×2 | ~3× song length | best result |

  <sub>*4 stems on an RTX 5070 Laptop GPU, including model loading.</sub>

- **2 / 4 / 6 stems** — vocals + instrumental · + drums, bass, other · + guitar, piano.
- **Lossless chain** — 32-bit float processing; export to **24-bit FLAC / WAV** or **320 kbps MP3 / AAC**, or Ogg Vorbis. Stems add back up to the original mix.
- **Batch queue** — drop many files or links at once; cancel or retry any of them.
- **Built-in stem mixer** — waveforms, solo / mute, per-stem volume, click-to-seek, Space to play.
- **Native and light** — a single Rust executable; the AI engine runs as a separate process.
- **CLI** for scripts and batch jobs.

## 📊 Quality / Kalite

Median SDR in dB (higher is better) on 8 tracks of the MUSDB18 test set, against the real studio stems:

| | Vocals | Drums | Bass | Other | Instrumental |
|---|---|---|---|---|---|
| Music Shredder v2 (Demucs htdemucs_ft) | 9.72 | 7.17 | 11.32 | 5.64 | 13.16 |
| **v3 High** | 12.89 | 7.22 | 11.35 | 6.42 | 16.17 |
| **v3 Ultra** | **13.34** | **7.31** | **11.36** | **6.61** | **16.59** |

+3.6 dB cleaner vocals and +3.4 dB cleaner instrumentals than v2. *(Small sample of 7-second previews; treat as indicative.)*

---

## ⌨ CLI / Komut satırı

```bash
music-shredder --check                       # FFmpeg, yt-dlp, engine and GPU status
music-shredder --install-engine              # one-time engine setup

music-shredder song.flac other.mp3 -q ultra -s 4 -f flac -o ./Stems
music-shredder "https://www.youtube.com/watch?v=..." -q high -s 2 -f wav
music-shredder --gui *.mp3                   # open files in the app's queue
```

| Option | Values | Default |
|---|---|---|
| `-q, --quality` | `fast` `high` `ultra` | `high` |
| `-s, --stems` | `2` `4` `6` | `4` |
| `-f, --format` | `flac` `wav` `mp3` `m4a` `ogg` | `flac` |
| `-o, --output` | folder | `~/Music/MusicShredder` |
| `--keep-temp` | keep intermediate files | off |

---

## 🛠 Build from source / Kaynaktan derleme

```bash
git clone https://github.com/omerseyfettinozd/Music-Shredder.git
cd Music-Shredder
cargo build --release          # binary: target/release/music-shredder
cargo test
```

Linux needs the ALSA and GUI headers: `libasound2-dev libgl1-mesa-dev libxkbcommon-dev libwayland-dev` (Debian/Ubuntu) or `alsa-lib` (Arch).

<details>
<summary>Project structure</summary>

```text
engine/worker.py      Python separation engine (embedded into the binary)
src/main.rs           GUI + CLI entry point
src/app.rs            egui UI: queue, settings, mixer
src/theme.rs          design tokens and shared widgets
src/engine.rs         venv install, self-check, JSON-lines bridge to worker.py
src/pipeline.rs       download → decode → separate → export
src/player.rs         sample-locked multi-stem player (rodio)
src/waveform.rs       waveform peaks
src/converter.rs      FFmpeg decode and high-quality export
src/downloader.rs     yt-dlp runner
src/tools.rs          binary discovery, paths, file manager helpers
src/config.rs         persistent settings
```

</details>

## Credits

Separation runs on [python-audio-separator](https://github.com/nomadkaraoke/python-audio-separator) with models by the UVR community (Kimberley Jensen, viperx, unwa) and Meta's [Demucs](https://github.com/facebookresearch/demucs). Downloads use [yt-dlp](https://github.com/yt-dlp/yt-dlp); audio I/O uses [FFmpeg](https://ffmpeg.org).

Only separate music you have the rights to use.

## License

MIT
