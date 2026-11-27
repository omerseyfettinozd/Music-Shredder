import os
from pathlib import Path

from music_shredder.tools import find_binary


def test_find_binary_prefers_local_search_dir(tmp_path: Path) -> None:
    exe_name = "ffmpeg.exe" if os.name == "nt" else "ffmpeg"
    fake_bin = tmp_path / exe_name
    fake_bin.write_text("stub", encoding="utf-8")

    found = find_binary("ffmpeg", search_dirs=[tmp_path])
    assert found == str(fake_bin)


def test_find_binary_missing_returns_none(tmp_path: Path) -> None:
    assert find_binary("definitely_nonexistent_audio_tool_xyz", search_dirs=[tmp_path]) is None
