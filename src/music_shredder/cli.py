from __future__ import annotations

import argparse
import sys
from pathlib import Path

from music_shredder.config import VALID_FORMATS, VALID_PRESETS
from music_shredder.pipeline import ShredRequest, run_pipeline
from music_shredder.tools import check_environment


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="music-shredder",
        description=(
            "Separate songs into stems (vocals, drums, bass, instrumental, beat) "
            "and convert formats."
        ),
    )
    source_group = parser.add_mutually_exclusive_group()
    source_group.add_argument("--url", help="YouTube or audio URL to download and separate")
    source_group.add_argument("--file", help="Local audio/video file to separate")
    parser.add_argument(
        "-o",
        "--output",
        default="MusicOutput",
        help="Output directory (default: MusicOutput)",
    )
    parser.add_argument(
        "-f",
        "--format",
        choices=VALID_FORMATS,
        default="mp3",
        help="Output audio format (default: mp3)",
    )
    parser.add_argument(
        "-p",
        "--preset",
        choices=VALID_PRESETS,
        default="standard_4stem",
        help="Separation quality/stem preset (default: standard_4stem)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="Check FFmpeg, yt-dlp, and Demucs availability and exit",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    if args.check:
        status = check_environment()
        print(f"Python: {status.python_exe}")
        print(f"FFmpeg: {status.ffmpeg_path or 'missing'}")
        print(f"FFprobe: {status.ffprobe_path or 'missing'}")
        print(f"yt-dlp: {'ok' if status.yt_dlp_available else 'missing'}")
        print(f"demucs: {'ok' if status.demucs_available else 'missing'}")
        return 0 if status.is_ready_for_local else 1

    if not args.url and not args.file:
        try:
            from music_shredder.gui import launch_gui
        except ImportError as exc:
            print(
                f"GUI could not start ({exc}).\n"
                "Install system Tk support (e.g. `sudo pacman -S tk` or `python3-tk`), "
                "or use CLI mode with `--url` / `--file`.",
                file=sys.stderr,
            )
            return 1

        launch_gui()
        return 0

    req = ShredRequest(
        source=args.file if args.file else args.url,
        is_local_file=bool(args.file),
        output_dir=Path(args.output),
        output_format=args.format,
        preset=args.preset,
    )
    result = run_pipeline(
        req,
        on_progress=lambda pct, msg: print(f"[{pct:5.1f}%] {msg}"),
    )
    print(f"Done! Output folder: {result.stem_folder}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
