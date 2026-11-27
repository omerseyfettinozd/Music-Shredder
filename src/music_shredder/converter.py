from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

from music_shredder.tools import find_ffmpeg, subprocess_creation_flags

AUDIO_EXTENSIONS = {".wav", ".mp3", ".flac", ".m4a", ".ogg"}
SUPPORTED_OUTPUT_FORMATS = ("wav", "mp3", "flac", "m4a", "ogg")


class Converter:
    @staticmethod
    def get_ffmpeg_path() -> str:
        path = find_ffmpeg()
        if not path:
            raise RuntimeError(
                "FFmpeg was not found. Install FFmpeg and ensure it is on your PATH."
            )
        return path

    @staticmethod
    def build_convert_command(
        ffmpeg_exe: str,
        input_path: Path,
        output_path: Path,
        output_format: str,
    ) -> list[str]:
        fmt = output_format.lower().lstrip(".")
        cmd = [ffmpeg_exe, "-y", "-i", str(input_path)]
        if fmt == "mp3":
            cmd.extend(["-codec:a", "libmp3lame", "-q:a", "2"])
        elif fmt == "m4a":
            cmd.extend(["-codec:a", "aac", "-b:a", "256k"])
        elif fmt == "ogg":
            cmd.extend(["-codec:a", "libvorbis", "-q:a", "6"])
        elif fmt == "flac":
            cmd.extend(["-codec:a", "flac"])
        cmd.append(str(output_path))
        return cmd

    @staticmethod
    def convert_to_format(
        input_path: str | Path,
        output_format: str,
        output_dir: str | Path | None = None,
        ffmpeg_exe: str | None = None,
    ) -> Path:
        src = Path(input_path)
        fmt = output_format.lower().lstrip(".")
        if fmt not in SUPPORTED_OUTPUT_FORMATS:
            raise ValueError(f"Unsupported output format: {output_format!r}")

        dest_dir = Path(output_dir) if output_dir else src.parent
        dest_dir.mkdir(parents=True, exist_ok=True)
        dest = dest_dir / f"{src.stem}.{fmt}"

        if src.resolve() == dest.resolve():
            return dest

        if src.suffix.lower().lstrip(".") == fmt:
            shutil.copy2(src, dest)
            return dest

        exe = ffmpeg_exe or Converter.get_ffmpeg_path()
        cmd = Converter.build_convert_command(exe, src, dest, fmt)
        subprocess.run(
            cmd,
            capture_output=True,
            check=True,
            creationflags=subprocess_creation_flags(),
        )
        return dest

    @staticmethod
    def convert_folder(
        input_folder: str | Path,
        output_format: str,
        remove_source_wav: bool = False,
        ffmpeg_exe: str | None = None,
    ) -> list[Path]:
        folder = Path(input_folder)
        fmt = output_format.lower().lstrip(".")
        converted: list[Path] = []
        for entry in sorted(folder.iterdir()):
            if entry.is_file() and entry.suffix.lower() in AUDIO_EXTENSIONS:
                out = Converter.convert_to_format(
                    entry,
                    fmt,
                    output_dir=folder,
                    ffmpeg_exe=ffmpeg_exe,
                )
                converted.append(out)
                if remove_source_wav and fmt != "wav" and entry.suffix.lower() == ".wav":
                    entry.unlink(missing_ok=True)
        return converted
