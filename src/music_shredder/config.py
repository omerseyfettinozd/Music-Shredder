from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass
from pathlib import Path

VALID_FORMATS = ("mp3", "wav", "flac", "m4a", "ogg")
VALID_PRESETS = ("fast_2stem", "standard_4stem", "high_4stem")


@dataclass
class AppConfig:
    output_dir: str = ""
    output_format: str = "mp3"
    preset: str = "standard_4stem"
    keep_temp: bool = False

    def __post_init__(self) -> None:
        if not self.output_dir:
            self.output_dir = str(Path.cwd() / "MusicOutput")
        self.sanitize()

    def sanitize(self) -> None:
        if self.output_format not in VALID_FORMATS:
            self.output_format = "mp3"
        if self.preset not in VALID_PRESETS:
            self.preset = "standard_4stem"

    @classmethod
    def config_path(cls) -> Path:
        if os.name == "nt":
            base = Path(os.environ.get("APPDATA", Path.home() / "AppData" / "Roaming"))
        else:
            base = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
        return base / "music-shredder" / "config.json"

    @classmethod
    def load(cls, path: Path | None = None) -> AppConfig:
        target = path or cls.config_path()
        try:
            raw = target.read_text(encoding="utf-8")
            data = json.loads(raw)
            if not isinstance(data, dict):
                return cls()
            cfg = cls(
                output_dir=str(data.get("output_dir", "")),
                output_format=str(data.get("output_format", "mp3")),
                preset=str(data.get("preset", "standard_4stem")),
                keep_temp=bool(data.get("keep_temp", False)),
            )
            cfg.sanitize()
            return cfg
        except (OSError, ValueError, TypeError):
            return cls()

    def save(self, path: Path | None = None) -> None:
        target = path or self.config_path()
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(json.dumps(asdict(self), indent=2), encoding="utf-8")
