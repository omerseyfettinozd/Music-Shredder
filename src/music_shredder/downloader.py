from __future__ import annotations

import threading
from collections.abc import Callable
from pathlib import Path
from urllib.parse import urlparse

from music_shredder.tools import find_ffmpeg


class DownloadCancelledError(RuntimeError):
    """Raised when the user cancels an active download."""


def is_valid_url(url: str) -> bool:
    parsed = urlparse(url.strip())
    return parsed.scheme in {"http", "https"} and bool(parsed.netloc)


class Downloader:
    def __init__(self, output_dir: str | Path = "temp_downloads", ffmpeg_path: str | None = None):
        self.output_dir = Path(output_dir)
        self.ffmpeg_path = ffmpeg_path

    def download_audio(
        self,
        url: str,
        on_progress: Callable[[float, str], None] | None = None,
        cancel_event: threading.Event | None = None,
    ) -> Path:
        """Download best audio stream from URL and extract to WAV."""
        clean_url = url.strip()
        if not is_valid_url(clean_url):
            raise ValueError(f"Invalid URL: {url!r}")

        self.output_dir.mkdir(parents=True, exist_ok=True)
        ffmpeg_bin = self.ffmpeg_path or find_ffmpeg()

        try:
            import yt_dlp
        except ImportError as exc:
            raise RuntimeError("yt-dlp is not installed. Run `pip install yt-dlp`.") from exc

        def hook(data: dict) -> None:
            if cancel_event and cancel_event.is_set():
                raise DownloadCancelledError("Download cancelled by user.")
            status = data.get("status")
            if status == "downloading" and on_progress:
                total = data.get("total_bytes") or data.get("total_bytes_estimate") or 0
                downloaded = data.get("downloaded_bytes") or 0
                pct = (downloaded / total * 100.0) if total else 0.0
                on_progress(min(max(pct, 0.0), 100.0), f"Downloading audio ({pct:.0f}%)")
            elif status == "finished" and on_progress:
                on_progress(100.0, "Extracting WAV audio...")

        ydl_opts: dict = {
            "format": "bestaudio/best",
            "outtmpl": str(self.output_dir / "%(title)s.%(ext)s"),
            "postprocessors": [
                {
                    "key": "FFmpegExtractAudio",
                    "preferredcodec": "wav",
                }
            ],
            "progress_hooks": [hook],
            "quiet": True,
            "no_warnings": True,
            "noplaylist": True,
        }

        if ffmpeg_bin:
            ydl_opts["ffmpeg_location"] = str(Path(ffmpeg_bin).parent)

        with yt_dlp.YoutubeDL(ydl_opts) as ydl:
            info = ydl.extract_info(clean_url, download=True)
            prepared = Path(ydl.prepare_filename(info))
            return prepared.with_suffix(".wav")
