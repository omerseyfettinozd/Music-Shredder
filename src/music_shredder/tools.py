from __future__ import annotations

import importlib.util
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class EnvironmentStatus:
    ffmpeg_path: str | None
    ffprobe_path: str | None
    python_exe: str
    demucs_available: bool
    yt_dlp_available: bool

    @property
    def is_ready_for_local(self) -> bool:
        return bool(self.ffmpeg_path and self.demucs_available)

    @property
    def is_ready_for_url(self) -> bool:
        return bool(self.ffmpeg_path and self.demucs_available and self.yt_dlp_available)


def find_binary(name: str, search_dirs: list[Path] | None = None) -> str | None:
    """Locate an executable across local bin folders or system PATH."""
    exe_name = f"{name}.exe" if os.name == "nt" else name
    candidates: list[Path] = []
    if search_dirs:
        candidates.extend(search_dirs)

    project_root = Path(__file__).resolve().parents[2]
    candidates.append(project_root / "bin")
    candidates.append(Path.cwd() / "bin")

    for directory in candidates:
        candidate = directory / exe_name
        if candidate.is_file():
            return str(candidate)

    return shutil.which(name) or shutil.which(exe_name)


def find_ffmpeg(search_dirs: list[Path] | None = None) -> str | None:
    return find_binary("ffmpeg", search_dirs=search_dirs)


def find_ffprobe(search_dirs: list[Path] | None = None) -> str | None:
    return find_binary("ffprobe", search_dirs=search_dirs)


def find_python_for_demucs() -> str:
    """Prefer a local venv/portable python if present, otherwise current interpreter."""
    project_root = Path(__file__).resolve().parents[2]
    if os.name == "nt":
        candidates = [
            project_root / ".venv" / "Scripts" / "python.exe",
            project_root / "python_env" / "python.exe",
        ]
    else:
        candidates = [
            project_root / ".venv" / "bin" / "python",
            project_root / "python_env" / "bin" / "python",
        ]
    for candidate in candidates:
        if candidate.is_file():
            return str(candidate)
    return sys.executable


def is_module_available(module_name: str, python_exe: str | None = None) -> bool:
    if python_exe is None or Path(python_exe) == Path(sys.executable):
        return importlib.util.find_spec(module_name) is not None
    try:
        check_code = (
            f"import importlib.util; "
            f"raise SystemExit(0 if importlib.util.find_spec({module_name!r}) else 1)"
        )
        proc = subprocess.run(
            [python_exe, "-c", check_code],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=5,
            check=False,
        )
        return proc.returncode == 0
    except OSError:
        return False


def check_environment() -> EnvironmentStatus:
    python_exe = find_python_for_demucs()
    return EnvironmentStatus(
        ffmpeg_path=find_ffmpeg(),
        ffprobe_path=find_ffprobe(),
        python_exe=python_exe,
        demucs_available=is_module_available("demucs", python_exe),
        yt_dlp_available=importlib.util.find_spec("yt_dlp") is not None,
    )


def subprocess_creation_flags() -> int:
    if os.name == "nt":
        return getattr(subprocess, "CREATE_NO_WINDOW", 0)
    return 0
