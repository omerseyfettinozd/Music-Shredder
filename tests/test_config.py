from pathlib import Path

from music_shredder.config import AppConfig


def test_config_roundtrip_and_sanitize(tmp_path: Path) -> None:
    cfg_path = tmp_path / "config.json"
    cfg = AppConfig(
        output_dir=str(tmp_path / "out"),
        output_format="invalid_fmt",
        preset="invalid_preset",
        keep_temp=True,
    )
    assert cfg.output_format == "mp3"
    assert cfg.preset == "standard_4stem"

    cfg.output_format = "flac"
    cfg.preset = "high_4stem"
    cfg.save(cfg_path)

    loaded = AppConfig.load(cfg_path)
    assert loaded.output_dir == str(tmp_path / "out")
    assert loaded.output_format == "flac"
    assert loaded.preset == "high_4stem"
    assert loaded.keep_temp is True


def test_config_load_corrupt_returns_default(tmp_path: Path) -> None:
    cfg_path = tmp_path / "corrupt.json"
    cfg_path.write_text("{not valid json", encoding="utf-8")
    loaded = AppConfig.load(cfg_path)
    assert loaded.output_format == "mp3"
    assert loaded.preset == "standard_4stem"
