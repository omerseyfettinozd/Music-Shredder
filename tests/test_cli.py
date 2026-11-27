from unittest.mock import patch

from music_shredder.cli import build_parser, main
from music_shredder.tools import EnvironmentStatus


def test_cli_parser_defaults() -> None:
    parser = build_parser()
    args = parser.parse_args(["--file", "song.mp3"])
    assert args.file == "song.mp3"
    assert args.format == "mp3"
    assert args.preset == "standard_4stem"
    assert args.output == "MusicOutput"


def test_cli_check_exit_codes() -> None:
    ready = EnvironmentStatus(
        ffmpeg_path="/usr/bin/ffmpeg",
        ffprobe_path="/usr/bin/ffprobe",
        python_exe="/usr/bin/python3",
        demucs_available=True,
        yt_dlp_available=True,
    )
    missing = EnvironmentStatus(
        ffmpeg_path=None,
        ffprobe_path=None,
        python_exe="/usr/bin/python3",
        demucs_available=False,
        yt_dlp_available=False,
    )

    with patch("music_shredder.cli.check_environment", return_value=ready):
        assert main(["--check"]) == 0

    with patch("music_shredder.cli.check_environment", return_value=missing):
        assert main(["--check"]) == 1
