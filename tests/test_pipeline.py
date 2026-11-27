from pathlib import Path
from unittest.mock import patch

import pytest

from music_shredder.pipeline import ShredRequest, run_pipeline


def test_pipeline_local_file_end_to_end(tmp_path: Path) -> None:
    local_audio = tmp_path / "my_song.wav"
    local_audio.write_bytes(b"WAV")
    out_dir = tmp_path / "output"
    stem_dir = out_dir / "htdemucs" / "my_song"
    stem_dir.mkdir(parents=True)
    (stem_dir / "vocals.wav").write_bytes(b"V")
    (stem_dir / "instrumental.wav").write_bytes(b"I")

    progress_log: list[tuple[float, str]] = []

    with (
        patch("music_shredder.pipeline.Separator.separate_audio", return_value=stem_dir),
        patch(
            "music_shredder.pipeline.Converter.convert_folder",
            return_value=[stem_dir / "vocals.mp3", stem_dir / "instrumental.mp3"],
        ),
    ):
        result = run_pipeline(
            ShredRequest(
                source=str(local_audio),
                is_local_file=True,
                output_dir=out_dir,
                output_format="mp3",
                preset="fast_2stem",
            ),
            on_progress=lambda pct, msg: progress_log.append((pct, msg)),
        )

    assert result.stem_folder == stem_dir
    assert len(result.output_files) == 2
    assert progress_log[0][0] == 20.0
    assert progress_log[-1][0] == 100.0


def test_pipeline_missing_local_file_raises(tmp_path: Path) -> None:
    with pytest.raises(FileNotFoundError):
        run_pipeline(
            ShredRequest(
                source=str(tmp_path / "missing.wav"),
                is_local_file=True,
                output_dir=tmp_path / "out",
            )
        )


def test_pipeline_cleans_temp_downloads_after_url(tmp_path: Path) -> None:
    out_dir = tmp_path / "output"
    temp_dir = out_dir / "temp_downloads"
    temp_dir.mkdir(parents=True)
    fake_dl = temp_dir / "song.wav"
    fake_dl.write_bytes(b"WAV")

    stem_dir = out_dir / "htdemucs" / "song"
    stem_dir.mkdir(parents=True)

    with (
        patch("music_shredder.pipeline.Downloader.download_audio", return_value=fake_dl),
        patch("music_shredder.pipeline.Separator.separate_audio", return_value=stem_dir),
        patch("music_shredder.pipeline.Converter.convert_folder", return_value=[]),
    ):
        run_pipeline(
            ShredRequest(
                source="https://youtube.com/watch?v=test",
                is_local_file=False,
                output_dir=out_dir,
                keep_temp=False,
            )
        )

    assert not temp_dir.exists()
