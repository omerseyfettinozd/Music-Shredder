<div align="center">

<img src="assets/logo.svg" alt="Music Shredder Logo" width="88" height="88" />

# Music Shredder

**Cross-platform AI audio stem separator & converter powered by Demucs, yt-dlp, and FFmpeg.**  
*Windows ve Linux için Demucs, yt-dlp ve FFmpeg tabanlı ses ayrıştırıcı (vokal, davul, bas, enstrümantal, beat) ve format dönüştürücü.*

[![Release](https://img.shields.io/github/v/release/omerseyfettinozd/Music-Shredder?style=for-the-badge&color=38E0D2&label=Release)](https://github.com/omerseyfettinozd/Music-Shredder/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/omerseyfettinozd/Music-Shredder/ci.yml?style=for-the-badge&label=CI)](https://github.com/omerseyfettinozd/Music-Shredder/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-FAB248?style=for-the-badge)](#installation--kurulum)
[![Tests](https://img.shields.io/badge/Tests-pytest%20%2B%20ruff-0EA5E9?style=for-the-badge)](#automated-tests--otomatik-testler)
[![License](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](#license)

</div>

---

## Features / Özellikler

- **YouTube / URL & Local File Input:** Paste a link or pick any local audio/video file (`.mp3`, `.wav`, `.flac`, `.m4a`, `.ogg`, `.mp4`, `.mkv`).
- **3 Separation Presets / 3 Ayrıştırma Modu:**
  - `fast_2stem` — Fast 2-stem split (`vocals` + `instrumental`)
  - `standard_4stem` — Balanced 4-stem split (`htdemucs`)
  - `high_4stem` — High quality (`htdemucs_ft --shifts 2`)
- **Automatic Beat Mix:** Renames `other` → `instrumental` and mixes `drums + bass + instrumental` into `beat` via FFmpeg.
- **Multi-Format Export:** Convert stems to `mp3`, `wav`, `flac`, `m4a`, or `ogg`.
- **Thread-Safe Studio GUI & Full CLI:** Live progress bar, cancel button, persistent config, and scriptable CLI mode.

---

## Installation / Kurulum

### Prerequisites
- **Python 3.10+**
- **FFmpeg** installed and on `PATH` (Linux: `sudo pacman -S ffmpeg` / `sudo apt install ffmpeg`; Windows: `winget install Gyan.FFmpeg`)

```bash
git clone https://github.com/omerseyfettinozd/Music-Shredder.git
cd Music-Shredder
python -m venv .venv

# Linux / macOS:
source .venv/bin/activate
# Windows PowerShell:
# .venv\Scripts\Activate.ps1

pip install -e ".[ai]"
```

---

## Usage / Kullanım

### GUI Mode
```bash
music-shredder
```

### CLI Mode
```bash
# Check environment (FFmpeg, yt-dlp, Demucs)
music-shredder --check

# Separate a local file into high-quality MP3 stems
music-shredder --file song.mp3 --preset high_4stem --format mp3 -o ./MusicOutput

# Download & separate from YouTube
music-shredder --url "https://www.youtube.com/watch?v=..." --preset fast_2stem --format wav
```

---

## Automated Tests / Otomatik Testler

```bash
pip install -e ".[dev]"
ruff check .
ruff format --check .
pytest -v
```

---

## Project Structure / Proje Yapısı

```text
Music-Shredder/
├── pyproject.toml
├── src/music_shredder/
│   ├── cli.py          # CLI & GUI entrypoint
│   ├── gui.py          # Thread-safe CustomTkinter studio UI
│   ├── pipeline.py     # End-to-end download/load -> separate -> convert
│   ├── downloader.py   # yt-dlp audio extraction with cancel support
│   ├── separator.py    # Demucs runner, progress parser & beat mixer
│   ├── converter.py    # FFmpeg multi-format stem converter
│   ├── tools.py        # Cross-platform binary & environment detection
│   └── config.py       # Persistent JSON user configuration
├── tests/              # Automated pytest suite (CLI, config, pipeline, tools, audio modules)
└── .github/workflows/  # Cross-platform CI (Linux + Windows) & Release automation
```

## License

MIT
