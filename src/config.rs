use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioFormat {
    Mp3,
    Wav,
    #[default]
    Flac,
    M4a,
    Ogg,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 5] = [
        AudioFormat::Flac,
        AudioFormat::Wav,
        AudioFormat::Mp3,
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

    pub fn detail(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "320 kbps",
            AudioFormat::Wav => "24-bit",
            AudioFormat::Flac => "24-bit lossless",
            AudioFormat::M4a => "AAC 320 kbps",
            AudioFormat::Ogg => "Vorbis q8",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().trim_start_matches('.') {
            "mp3" => Some(AudioFormat::Mp3),
            "wav" => Some(AudioFormat::Wav),
            "flac" => Some(AudioFormat::Flac),
            "m4a" | "aac" => Some(AudioFormat::M4a),
            "ogg" => Some(AudioFormat::Ogg),
            _ => None,
        }
    }
}

/// Separation quality tier. Maps to model choices inside `engine/worker.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Quality {
    Fast,
    #[default]
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Fast, Quality::High, Quality::Ultra];

    pub fn id(self) -> &'static str {
        match self {
            Quality::Fast => "fast",
            Quality::High => "high",
            Quality::Ultra => "ultra",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Quality::Fast => "Fast",
            Quality::High => "High",
            Quality::Ultra => "Ultra",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Quality::Fast => "BS-RoFormer · htdemucs",
            Quality::High => "MelBand RoFormer · htdemucs_ft",
            Quality::Ultra => "MelBand + BS-RoFormer ensemble",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fast" => Some(Quality::Fast),
            "high" => Some(Quality::High),
            "ultra" | "max" => Some(Quality::Ultra),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StemSet {
    Two,
    #[default]
    Four,
    Six,
}

impl StemSet {
    pub const ALL: [StemSet; 3] = [StemSet::Two, StemSet::Four, StemSet::Six];

    pub fn count(self) -> u8 {
        match self {
            StemSet::Two => 2,
            StemSet::Four => 4,
            StemSet::Six => 6,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            StemSet::Two => "2 stems",
            StemSet::Four => "4 stems",
            StemSet::Six => "6 stems",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            StemSet::Two => "Vocals · Instrumental",
            StemSet::Four => "+ Drums · Bass · Other",
            StemSet::Six => "+ Guitar · Piano",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "2" => Some(StemSet::Two),
            "4" => Some(StemSet::Four),
            "6" => Some(StemSet::Six),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub output_dir: String,
    pub output_format: AudioFormat,
    pub quality: Quality,
    pub stems: StemSet,
    pub keep_temp: bool,
    pub show_log: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_out = directories::UserDirs::new()
            .and_then(|u| u.audio_dir().map(|p| p.join("MusicShredder")))
            .or_else(|| std::env::current_dir().ok().map(|p| p.join("MusicOutput")))
            .unwrap_or_else(|| PathBuf::from("MusicOutput"));
        Self {
            output_dir: default_out.to_string_lossy().into_owned(),
            output_format: AudioFormat::Flac,
            quality: Quality::High,
            stems: StemSet::Four,
            keep_temp: false,
            show_log: false,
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
    fn parsing() {
        assert_eq!(AudioFormat::parse(".MP3"), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::parse("aac"), Some(AudioFormat::M4a));
        assert_eq!(AudioFormat::parse("wma"), None);
        assert_eq!(Quality::parse("ULTRA"), Some(Quality::Ultra));
        assert_eq!(Quality::parse("nope"), None);
        assert_eq!(StemSet::parse("6").map(StemSet::count), Some(6));
    }

    #[test]
    fn old_config_files_still_load() {
        let dir = std::env::temp_dir().join("music_shredder_cfg_legacy");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("config.json");
        fs::write(
            &path,
            r#"{"output_dir":"/tmp/x","output_format":"Mp3","preset":"High4Stem","source_mode":"Url"}"#,
        )
        .expect("write");
        let cfg = AppConfig::load_from(&path);
        assert_eq!(cfg.output_dir, "/tmp/x");
        assert_eq!(cfg.output_format, AudioFormat::Mp3);
        assert_eq!(cfg.quality, Quality::High);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join("music_shredder_cfg_rt");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("config.json");
        let cfg = AppConfig {
            output_dir: "/tmp/stems".into(),
            output_format: AudioFormat::Wav,
            quality: Quality::Ultra,
            stems: StemSet::Six,
            keep_temp: true,
            show_log: true,
        };
        cfg.save_to(&path);
        let loaded = AppConfig::load_from(&path);
        assert_eq!(loaded.quality, Quality::Ultra);
        assert_eq!(loaded.stems, StemSet::Six);
        assert_eq!(loaded.output_format, AudioFormat::Wav);
        let _ = fs::remove_dir_all(&dir);
    }
}
