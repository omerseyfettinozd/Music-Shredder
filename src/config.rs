use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioFormat {
    #[default]
    Mp3,
    Wav,
    Flac,
    M4a,
    Ogg,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 5] = [
        AudioFormat::Mp3,
        AudioFormat::Wav,
        AudioFormat::Flac,
        AudioFormat::M4a,
        AudioFormat::Ogg,
    ];

    pub fn ext(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::Wav => "wav",
            AudioFormat::Flac => "flac",
            AudioFormat::M4a => "m4a",
            AudioFormat::Ogg => "ogg",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().trim_start_matches('.') {
            "mp3" => Some(AudioFormat::Mp3),
            "wav" => Some(AudioFormat::Wav),
            "flac" => Some(AudioFormat::Flac),
            "m4a" => Some(AudioFormat::M4a),
            "ogg" => Some(AudioFormat::Ogg),
            _ => None,
        }
    }
}

#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SeparationPreset {
    Fast2Stem,
    #[default]
    Standard4Stem,
    High4Stem,
}

impl SeparationPreset {
    #[allow(dead_code)]
    pub const ALL: [SeparationPreset; 3] = [
        SeparationPreset::Fast2Stem,
        SeparationPreset::Standard4Stem,
        SeparationPreset::High4Stem,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SeparationPreset::Fast2Stem => "fast_2stem",
            SeparationPreset::Standard4Stem => "standard_4stem",
            SeparationPreset::High4Stem => "high_4stem",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SeparationPreset::Fast2Stem => "Fast (2-Stem: Vocals + Instrumental)",
            SeparationPreset::Standard4Stem => "Standard (4-Stem: htdemucs)",
            SeparationPreset::High4Stem => "High Quality (4-Stem: htdemucs_ft)",
        }
    }

    pub fn model(self) -> &'static str {
        match self {
            SeparationPreset::Fast2Stem | SeparationPreset::Standard4Stem => "htdemucs",
            SeparationPreset::High4Stem => "htdemucs_ft",
        }
    }

    pub fn shifts(self) -> u8 {
        match self {
            SeparationPreset::Fast2Stem | SeparationPreset::Standard4Stem => 1,
            SeparationPreset::High4Stem => 2,
        }
    }

    pub fn two_stems(self) -> Option<&'static str> {
        match self {
            SeparationPreset::Fast2Stem => Some("vocals"),
            _ => None,
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fast_2stem" => Some(SeparationPreset::Fast2Stem),
            "standard_4stem" => Some(SeparationPreset::Standard4Stem),
            "high_4stem" => Some(SeparationPreset::High4Stem),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SourceMode {
    #[default]
    Url,
    LocalFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub output_dir: String,
    pub output_format: AudioFormat,
    pub preset: SeparationPreset,
    pub source_mode: SourceMode,
    pub keep_temp: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_out = directories::UserDirs::new()
            .and_then(|u| u.audio_dir().map(|p| p.join("MusicShredder")))
            .or_else(|| std::env::current_dir().ok().map(|p| p.join("MusicOutput")))
            .unwrap_or_else(|| PathBuf::from("MusicOutput"));
        Self {
            output_dir: default_out.to_string_lossy().into_owned(),
            output_format: AudioFormat::Mp3,
            preset: SeparationPreset::Standard4Stem,
            source_mode: SourceMode::Url,
            keep_temp: false,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        let proj = directories::ProjectDirs::from("com", "omerseyfettinozd", "music-shredder")?;
        Some(proj.config_dir().join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(path) = Self::config_path() {
            self.save_to(&path);
        }
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_and_preset_parsing() {
        assert_eq!(AudioFormat::parse(".MP3"), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::parse("flac"), Some(AudioFormat::Flac));
        assert_eq!(AudioFormat::parse("wma"), None);

        assert_eq!(
            SeparationPreset::parse("fast_2stem"),
            Some(SeparationPreset::Fast2Stem)
        );
        assert_eq!(SeparationPreset::High4Stem.model(), "htdemucs_ft");
        assert_eq!(SeparationPreset::High4Stem.shifts(), 2);
        assert_eq!(SeparationPreset::Fast2Stem.two_stems(), Some("vocals"));
        assert_eq!(SeparationPreset::parse("unknown"), None);
    }

    #[test]
    fn config_save_load_roundtrip() {
        let dir = std::env::temp_dir().join("music_shredder_cfg_test");
        let _ = fs::remove_dir_all(&dir);
        let cfg_path = dir.join("config.json");

        let cfg = AppConfig {
            output_dir: "/tmp/stems".into(),
            output_format: AudioFormat::Flac,
            preset: SeparationPreset::High4Stem,
            source_mode: SourceMode::LocalFile,
            keep_temp: true,
        };
        cfg.save_to(&cfg_path);

        let loaded = AppConfig::load_from(&cfg_path);
        assert_eq!(loaded.output_dir, "/tmp/stems");
        assert_eq!(loaded.output_format, AudioFormat::Flac);
        assert_eq!(loaded.preset, SeparationPreset::High4Stem);
        assert_eq!(loaded.source_mode, SourceMode::LocalFile);
        assert!(loaded.keep_temp);

        let _ = fs::remove_dir_all(&dir);
    }
}
