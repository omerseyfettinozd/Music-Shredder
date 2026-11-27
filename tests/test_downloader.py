import sys
import threading
from pathlib import Path
from types import SimpleNamespace

import pytest

from music_shredder.downloader import DownloadCancelledError, Downloader, is_valid_url


def test_url_validation() -> None:
    assert is_valid_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
    assert is_valid_url("http://youtu.be/abc123")
    assert not is_valid_url("ftp://example.com/song.mp3")
    assert not is_valid_url("not a url")
    assert not is_valid_url("")


def test_downloader_rejects_invalid_url(tmp_path: Path) -> None:
    dl = Downloader(output_dir=tmp_path)
    with pytest.raises(ValueError, match="Invalid URL"):
        dl.download_audio("invalid-url")


def test_downloader_uses_yt_dlp_and_returns_wav_path(tmp_path: Path, monkeypatch) -> None:
    captured_opts: dict = {}

    class FakeYDL:
        def __init__(self, opts):
            captured_opts.update(opts)

        def __enter__(self):
            return self

        def __exit__(self, *_args):
            return False

        def extract_info(self, url, download=True):
            assert download is True
            for hook in captured_opts["progress_hooks"]:
                hook({"status": "downloading", "downloaded_bytes": 50, "total_bytes": 100})
                hook({"status": "finished"})
            return {"title": "Test Song", "ext": "webm"}

        def prepare_filename(self, info):
            return str(tmp_path / f"{info['title']}.{info['ext']}")

    monkeypatch.setitem(sys.modules, "yt_dlp", SimpleNamespace(YoutubeDL=FakeYDL))

    events: list[tuple[float, str]] = []
    dl = Downloader(output_dir=tmp_path, ffmpeg_path="/usr/bin/ffmpeg")
    out = dl.download_audio(
        "https://www.youtube.com/watch?v=test",
        on_progress=lambda pct, msg: events.append((pct, msg)),
    )

    assert out == tmp_path / "Test Song.wav"
    assert captured_opts["ffmpeg_location"] == "/usr/bin"
    assert any(pct == 50.0 for pct, _ in events)
    assert events[-1][0] == 100.0


def test_downloader_respects_cancel_event(tmp_path: Path, monkeypatch) -> None:
    cancel = threading.Event()
    cancel.set()

    class FakeYDL:
        def __init__(self, opts):
            self.opts = opts

        def __enter__(self):
            return self

        def __exit__(self, *_args):
            return False

        def extract_info(self, _url, download=True):
            for hook in self.opts["progress_hooks"]:
                hook({"status": "downloading", "downloaded_bytes": 10, "total_bytes": 100})
            return {}

    monkeypatch.setitem(sys.modules, "yt_dlp", SimpleNamespace(YoutubeDL=FakeYDL))

    dl = Downloader(output_dir=tmp_path)
    with pytest.raises(DownloadCancelledError):
        dl.download_audio("https://example.com/audio", cancel_event=cancel)
