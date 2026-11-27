import io
import threading
from pathlib import Path
from unittest.mock import patch

import pytest

from music_shredder.separator import (
    SeparationCancelledError,
    Separator,
    parse_demucs_progress,
)


def test_parse_demucs_progress() -> None:
    assert parse_demucs_progress(" 42%|████▏     | 12/28 [00:05<00:06]") == 42.0
    assert parse_demucs_progress("100%|██████████| 28/28") == 100.0
    assert parse_demucs_progress("Separating track...") is None


def test_build_demucs_command_presets(tmp_path: Path) -> None:
    src = tmp_path / "song.wav"
    out = tmp_path / "out"

    fast = Separator("fast_2stem", python_exe="python3").build_demucs_command(src, out)
    assert "--two-stems" in fast
    assert "vocals" in fast
    assert "htdemucs" in fast

    high = Separator("high_4stem", python_exe="python3").build_demucs_command(src, out)
    assert "htdemucs_ft" in high
    assert "--shifts" in high and "2" in high


def test_post_process_renames_and_mixes_beat(tmp_path: Path) -> None:
    for name in ("vocals.wav", "drums.wav", "bass.wav", "other.wav"):
        (tmp_path / name).write_bytes(b"WAV")

    def fake_run(cmd, **_kwargs):
        Path(cmd[-1]).write_bytes(b"BEAT")

    with patch("music_shredder.separator.subprocess.run", side_effect=fake_run) as mock_run:
        created = Separator.post_process(tmp_path, ffmpeg_path="/usr/bin/ffmpeg")

    assert not (tmp_path / "other.wav").exists()
    assert (tmp_path / "instrumental.wav").exists()
    assert (tmp_path / "beat.wav").exists()
    assert mock_run.call_count == 1
    assert {p.name for p in created} == {"instrumental.wav", "beat.wav"}


def test_post_process_2stem_renames_no_vocals(tmp_path: Path) -> None:
    (tmp_path / "vocals.wav").write_bytes(b"WAV")
    (tmp_path / "no_vocals.wav").write_bytes(b"WAV")

    with patch("music_shredder.separator.subprocess.run") as mock_run:
        created = Separator.post_process(tmp_path, ffmpeg_path="/usr/bin/ffmpeg")

    mock_run.assert_not_called()
    assert not (tmp_path / "no_vocals.wav").exists()
    assert (tmp_path / "instrumental.wav").exists()
    assert [p.name for p in created] == ["instrumental.wav"]


def test_separate_audio_streams_progress_and_handles_cancel(tmp_path: Path) -> None:
    src = tmp_path / "track.wav"
    src.write_bytes(b"WAV")
    cancel = threading.Event()

    class FakeProc:
        def __init__(self):
            self.stderr = io.StringIO(" 25%|██|\n 75%|██████|\n")
            self.terminated = False

        def terminate(self):
            self.terminated = True

        def wait(self, timeout=None):
            return 0

    proc = FakeProc()
    cancel.set()

    with patch("music_shredder.separator.subprocess.Popen", return_value=proc):
        sep = Separator("standard_4stem", python_exe="python3")
        with pytest.raises(SeparationCancelledError):
            sep.separate_audio(src, tmp_path / "out", cancel_event=cancel)

    assert proc.terminated is True
