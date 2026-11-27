fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        embed_windows_resources();
    }
}

#[cfg(windows)]
fn embed_windows_resources() {
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "Music Shredder");
    res.set("FileDescription", "AI Audio Stem Separator & Converter");
    res.set("LegalCopyright", "MIT License");
    if let Err(err) = res.compile() {
        println!("cargo:warning=Failed to embed Windows resources: {err}");
    }
}

#[cfg(not(windows))]
fn embed_windows_resources() {
    if std::process::Command::new("x86_64-w64-mingw32-windres")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }

    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let out_dir = std::path::PathBuf::from(out_dir);
    let rc_path = out_dir.join("music_shredder.rc");
    let obj_path = out_dir.join("music_shredder_res.o");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    let icon_path = std::path::PathBuf::from(&manifest_dir)
        .join("assets")
        .join("icon.ico");
    let rc_content = format!(
        "1 ICON \"{}\"\n",
        icon_path.to_string_lossy().replace('\\', "\\\\")
    );

    if std::fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    let status = std::process::Command::new("x86_64-w64-mingw32-windres")
        .arg(&rc_path)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj_path)
        .status();

    if let Ok(s) = status
        && s.success()
    {
        println!("cargo:rustc-link-arg={}", obj_path.display());
    }
}
