from __future__ import annotations

import shutil
import threading
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from music_shredder.converter import Converter
from music_shredder.downloader import Downloader
from music_shredder.separator import Separator


@dataclass(frozen=True)
class ShredRequest:
    source: str
    is_local_file: bool
    output_dir: Path
    output_format: str = "mp3"
    preset: str = "standard_4stem"
    keep_temp: bool = False


@dataclass(frozen=True)
class ShredResult:
    stem_folder: Path
    output_files: list[Path]


def run_pipeline(
    request: ShredRequest,
    on_progress: Callable[[float, str], None] | None = None,
    cancel_event: threading.Event | None = None,
) -> ShredResult:
    """Execute end-to-end download/load -> separate -> convert workflow."""
    output_root = Path(request.output_dir)
    output_root.mkdir(parents=True, exist_ok=True)
    temp_dir = output_root / "temp_downloads"

    def emit(pct: float, msg: str) -> None:
        if on_progress:
            on_progress(min(max(pct, 0.0), 100.0), msg)

    if cancel_event and cancel_event.is_set():
        raise RuntimeError("Operation cancelled before start.")

    downloaded_temp = False
    if request.is_local_file:
        input_audio = Path(request.source)
        if not input_audio.is_file():
            raise FileNotFoundError(f"Input file not found: {input_audio}")
        emit(20.0, f"Loaded local file: {input_audio.name}")
    else:
        emit(2.0, "Starting audio download...")
        downloader = Downloader(output_dir=temp_dir)
        input_audio = downloader.download_audio(
            request.source,
            on_progress=lambda pct, msg: emit(pct * 0.25, msg),
            cancel_event=cancel_event,
        )
        downloaded_temp = True
        emit(25.0, f"Downloaded: {input_audio.name}")

    try:
        emit(28.0, f"Separating stems ({request.preset})...")
        separator = Separator(preset_id=request.preset)
        stem_folder = separator.separate_audio(
            input_audio,
            output_root,
            on_progress=lambda pct, msg: emit(28.0 + pct * 0.60, msg),
            cancel_event=cancel_event,
        )

        emit(90.0, f"Converting stems to .{request.output_format}...")
        converted = Converter.convert_folder(
            stem_folder,
            request.output_format,
            remove_source_wav=(request.output_format != "wav"),
        )
        emit(100.0, f"Completed! {len(converted)} files ready.")
        return ShredResult(stem_folder=stem_folder, output_files=converted)
    finally:
        if downloaded_temp and not request.keep_temp and temp_dir.exists():
            shutil.rmtree(temp_dir, ignore_errors=True)
