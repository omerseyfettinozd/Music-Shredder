use std::env;
use std::path::{Path, PathBuf};

pub fn executable_name(base: &str) -> String {
    if cfg!(windows) && !base.ends_with(".exe") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

pub fn find_binary_in(name: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    let exe = executable_name(name);
    for dir in search_dirs {
        let candidate = dir.join(&exe);
        if candidate.is_file() {
            return Some(candidate);
        }
        let plain = dir.join(name);
        if plain.is_file() {
            return Some(plain);
        }
    }

    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn default_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.to_path_buf());
        dirs.push(parent.join("bin"));
    }
    if let Some(data) = app_data_dir() {
        dirs.push(data.join("bin"));
    }
    if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
        dirs.push(home.join(".local").join("bin"));
    }
    dirs
}

pub fn find_binary(name: &str) -> Option<PathBuf> {
    find_binary_in(name, &default_search_dirs())
}

pub fn app_data_dir() -> Option<PathBuf> {
    let proj = directories::ProjectDirs::from("com", "omerseyfettinozd", "music-shredder")?;
    Some(proj.data_local_dir().to_path_buf())
}

pub fn apply_no_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

pub fn prepend_path_dir(dir: &Path) -> String {
    let existing = env::var("PATH").unwrap_or_default();
    if existing.is_empty() {
        dir.to_string_lossy().into_owned()
    } else {
        let sep = if cfg!(windows) { ";" } else { ":" };
        format!("{}{sep}{existing}", dir.display())
    }
}

/// Make a string safe to use as a single folder name on every OS.
pub fn sanitize_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    let mut out: String = trimmed.chars().take(120).collect();
    if out.is_empty() {
        out = "track".to_string();
    }
    out
}

pub fn open_in_file_manager(target: &Path) {
    if !target.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(target).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(target).spawn();
}

/// `file://` URI with everything except unreserved characters and `/`
/// percent-encoded (spaces, commas, brackets, non-ASCII names).
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn file_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(*b as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Show a file selected in the file manager without opening (playing) it.
pub fn reveal_in_file_manager(file: &Path) {
    if !file.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", file.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(file)
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // freedesktop FileManager1 selects the item (Dolphin, Nautilus, Nemo...).
        let uri = file_uri(file);
        let shown = std::process::Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.FileManager1",
                "--type=method_call",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &format!("array:string:{uri}"),
                "string:",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !shown && let Some(parent) = file.parent() {
            open_in_file_manager(parent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn find_binary_in_custom_dir() {
        let dir = env::temp_dir().join("music_shredder_tools_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        let bin = dir.join(executable_name("ffmpeg"));
        fs::write(&bin, b"stub").expect("write");
        let found = find_binary_in("ffmpeg", std::slice::from_ref(&dir));
        assert_eq!(found.as_deref(), Some(bin.as_path()));
        assert!(
            find_binary_in("definitely_missing_tool_123", std::slice::from_ref(&dir)).is_none()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_uris_are_percent_encoded() {
        assert_eq!(
            file_uri(Path::new("/m/A, B (live)/şarkı.flac")),
            "file:///m/A%2C%20B%20%28live%29/%C5%9Fark%C4%B1.flac"
        );
    }

    #[test]
    fn sanitizes_folder_names() {
        assert_eq!(sanitize_name("AC/DC: Back?"), "AC_DC_ Back_");
        assert_eq!(sanitize_name("  ...  "), "track");
        assert_eq!(sanitize_name("Normal Song"), "Normal Song");
    }
}
