from __future__ import annotations

import os
import re
import subprocess
import threading
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from music_shredder.tools import (
    find_ffmpeg,
    find_python_for_demucs,
    subprocess_creation_flags,
)

PROGRESS_RE = re.compile(r"(\d{1,3})%\|")


@dataclass(frozen=True)
class SeparationPreset:
    id: str
    label: str
    model: str
    two_stems: str | None = None
    shifts: int = 1


PRESETS: dict[str, SeparationPreset] = {
    "fast_2stem": SeparationPreset(
        id="fast_2stem",
        label="Fast (2-Stem: Vocals + Instrumental)",
        model="htdemucs",
        two_stems="vocals",
        shifts=1,
    ),
    "standard_4stem": SeparationPreset(
        id="standard_4stem",
        label="Standard (4-Stem: htdemucs)",
        model="htdemucs",
        two_stems=None,
        shifts=1,
    ),
    "high_4stem": SeparationPreset(
        id="high_4stem",
        label="High Quality (4-Stem: htdemucs_ft)",
        model="htdemucs_ft",
        two_stems=None,
        shifts=2,
    ),
}


def parse_demucs_progress(line: str) -> float | None:
    """Extract tqdm percentage from Demucs stderr line."""
    match = PROGRESS_RE.search(line)
    if not match:
        return None
    value = int(match.group(1))
    return float(min(max(value, 0), 100))


class SeparationCancelledError(RuntimeError):
    """Raised when audio separation is cancelled by the user."""


class Separator:
    def __init__(
        self,
        preset_id: str = "standard_4stem",
        python_exe: str | None = None,
        ffmpeg_path: str | None = None,
    ):
        if preset_id not in PRESETS:
            raise ValueError(f"Unknown separation preset: {preset_id!r}")
        self.preset = PRESETS[preset_id]
        self.python_exe = python_exe
        self.ffmpeg_path = ffmpeg_path

    def build_demucs_command(self, input_path: Path, output_dir: Path) -> list[str]:
        exe = self.python_exe or find_python_for_demucs()
        cmd = [
            exe,
            "-m",
            "demucs",
            "-n",
            self.preset.model,
            "--shifts",
            str(self.preset.shifts),
            "-o",
            str(output_dir),
        ]
        if self.preset.two_stems:
            cmd.extend(["--two-stems", self.preset.two_stems])
        cmd.append(str(input_path))
        return cmd

    def separate_audio(
        self,
        input_path: str | Path,
        output_dir: str | Path,
        on_progress: Callable[[float, str], None] | None = None,
        cancel_event: threading.Event | None = None,
    ) -> Path:
        src = Path(input_path)
        out_root = Path(output_dir)
        out_root.mkdir(parents=True, exist_ok=True)

        cmd = self.build_demucs_command(src, out_root)
        env = os.environ.copy()
        ffmpeg_bin = self.ffmpeg_path or find_ffmpeg()
        if ffmpeg_bin:
            ffmpeg_dir = str(Path(ffmpeg_bin).parent)
            env["PATH"] = ffmpeg_dir + os.pathsep + env.get("PATH", "")

        process = subprocess.Popen(
            cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=env,
            creationflags=subprocess_creation_flags(),
        )

        stderr_lines: list[str] = []
        assert process.stderr is not None
        for raw_line in iter(process.stderr.readline, ""):
            if cancel_event and cancel_event.is_set():
                process.terminate()
                process.wait(timeout=5)
                raise SeparationCancelledError("Separation cancelled by user.")
            line = raw_line.strip()
            if line:
                stderr_lines.append(line)
                pct = parse_demucs_progress(line)
                if pct is not None and on_progress:
                    on_progress(pct, f"Separating stems ({pct:.0f}%)")

        returncode = process.wait()
        if cancel_event and cancel_event.is_set():
            raise SeparationCancelledError("Separation cancelled by user.")
        if returncode != 0:
            tail = "\n".join(stderr_lines[-8:])
            raise RuntimeError(f"Demucs failed (exit {returncode}): {tail}")

        stem_folder = self._resolve_stem_folder(out_root, src.stem)
        self.post_process(stem_folder, ffmpeg_path=ffmpeg_bin)
        return stem_folder

    def _resolve_stem_folder(self, output_dir: Path, track_stem: str) -> Path:
        primary = output_dir / self.preset.model / track_stem
        if primary.exists():
            return primary
        fallback = output_dir / "htdemucs" / track_stem
        if fallback.exists():
            return fallback
        raise FileNotFoundError(
            f"Expected Demucs output folder not found under {output_dir / self.preset.model}"
        )

    @staticmethod
    def post_process(stem_folder: str | Path, ffmpeg_path: str | None = None) -> list[Path]:
        """Rename `other.wav` -> `instrumental.wav` and mix `beat.wav` when 4 stems exist."""
        folder = Path(stem_folder)
        created: list[Path] = []

        # 2-stem mode produces vocals.wav and no_vocals.wav
        no_vocals = folder / "no_vocals.wav"
        inst_path = folder / "instrumental.wav"
        other_path = folder / "other.wav"

        if other_path.exists():
            other_path.replace(inst_path)
            created.append(inst_path)
        elif no_vocals.exists() and not inst_path.exists():
            no_vocals.replace(inst_path)
            created.append(inst_path)

        drums = folder / "drums.wav"
        bass = folder / "bass.wav"
        beat = folder / "beat.wav"

        if drums.exists() and bass.exists() and inst_path.exists():
            exe = ffmpeg_path or find_ffmpeg() or "ffmpeg"
            cmd = [
                exe,
                "-y",
                "-i",
                str(drums),
                "-i",
                str(bass),
                "-i",
                str(inst_path),
                "-filter_complex",
                "amix=inputs=3:duration=first:dropout_transition=0",
                str(beat),
            ]
            subprocess.run(
                cmd,
                capture_output=True,
                check=True,
                creationflags=subprocess_creation_flags(),
            )
            created.append(beat)

        return created
