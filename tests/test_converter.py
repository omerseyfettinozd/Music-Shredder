from pathlib import Path
from unittest.mock import patch

import pytest

from music_shredder.converter import Converter


def test_build_convert_command_mp3(tmp_path: Path) -> None:
    src = tmp_path / "vocals.wav"
    dst = tmp_path / "vocals.mp3"
    cmd = Converter.build_convert_command("ffmpeg", src, dst, "mp3")
    assert cmd[:4] == ["ffmpeg", "-y", "-i", str(src)]
    assert "libmp3lame" in cmd
    assert cmd[-1] == str(dst)


def test_convert_unsupported_format_raises(tmp_path: Path) -> None:
    src = tmp_path / "song.wav"
    src.write_bytes(b"RIFF")
    with pytest.raises(ValueError, match="Unsupported output format"):
        Converter.convert_to_format(src, "wma")


def test_convert_same_format_copies_without_ffmpeg(tmp_path: Path) -> None:
    src_dir = tmp_path / "src"
    out_dir = tmp_path / "out"
    src_dir.mkdir()
    src = src_dir / "drums.wav"
    src.write_bytes(b"WAVDATA")

    with patch("music_shredder.converter.subprocess.run") as mock_run:
        result = Converter.convert_to_format(src, "wav", output_dir=out_dir)
        mock_run.assert_not_called()

    assert result == out_dir / "drums.wav"
    assert result.read_bytes() == b"WAVDATA"


def test_convert_folder_invokes_ffmpeg_and_cleans_wav(tmp_path: Path) -> None:
    for stem in ("vocals.wav", "drums.wav", "notes.txt"):
        (tmp_path / stem).write_bytes(b"data")

    def fake_run(cmd, **_kwargs):
        Path(cmd[-1]).write_bytes(b"MP3DATA")

    with patch("music_shredder.converter.subprocess.run", side_effect=fake_run) as mock_run:
        outputs = Converter.convert_folder(
            tmp_path,
            "mp3",
            remove_source_wav=True,
            ffmpeg_exe="/usr/bin/ffmpeg",
        )

    assert mock_run.call_count == 2
    assert {p.name for p in outputs} == {"vocals.mp3", "drums.mp3"}
    assert not (tmp_path / "vocals.wav").exists()
    assert not (tmp_path / "drums.wav").exists()
    assert (tmp_path / "notes.txt").exists()
