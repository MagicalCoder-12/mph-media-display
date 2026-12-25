//! Embed the multi-resolution Windows icon without requiring a resource compiler.
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn word(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}
fn dword(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}
fn read_word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}
fn read_dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8], flags: u16) {
    dword(out, data.len() as u32);
    dword(out, 32);
    word(out, 0xffff);
    word(out, kind);
    word(out, 0xffff);
    word(out, id);
    dword(out, 0);
    word(out, flags);
    word(out, 0);
    dword(out, 0);
    dword(out, 0);
    out.extend(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

/// Fetch the pinned FFmpeg binary if it is not present locally.
fn ensure_bundled_ffmpeg(source: &Path) -> bool {
    if source.is_file() {
        return true;
    }
    let script = PathBuf::from("scripts/fetch-ffmpeg.ps1");
    if !script.is_file() {
        return false;
    }
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .status();
    matches!(status, Ok(status) if status.success()) && source.is_file()
}

/// Copy the bundled ffmpeg.exe next to the built executable so `cargo run`,
/// `cargo build` and `cargo test` all use the same binary as the installed app.
fn copy_bundled_ffmpeg() {
    let source = PathBuf::from("vendor/ffmpeg/ffmpeg.exe");
    println!("cargo:rerun-if-changed=vendor/ffmpeg/ffmpeg.exe");
    if !ensure_bundled_ffmpeg(&source) {
        println!("cargo:warning=bundled ffmpeg.exe is missing; run scripts/fetch-ffmpeg.ps1");
        return;
    }
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    // OUT_DIR is target/<profile>/build/<crate>/<hash>/out
    let Some(profile_dir) = Path::new(&out_dir).ancestors().nth(4) else {
        return;
    };
    let destination = profile_dir.join("ffmpeg.exe");
    let needs_copy = match (fs::metadata(&source), fs::metadata(&destination)) {
        (Ok(src), Ok(dst)) => {
            src.len() != dst.len()
                || src
                    .modified()
                    .ok()
                    .zip(dst.modified().ok())
                    .is_some_and(|(src_time, dst_time)| src_time > dst_time)
        }
        _ => true,
    };
    if needs_copy && fs::copy(&source, &destination).is_err() {
        println!(
            "cargo:warning=bundled ffmpeg.exe could not be copied to {}",
            destination.display()
        );
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        copy_bundled_ffmpeg();
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let icon = fs::read("assets/app-icon.ico").expect("read Windows icon");
    assert_eq!(read_word(&icon, 2), 1, "expected an ICO file");
    let count = read_word(&icon, 4);
    let mut resources = Vec::new();
    resource(&mut resources, 0, 0, &[], 0);
    let mut group = Vec::new();
    word(&mut group, 0);
    word(&mut group, 1);
    word(&mut group, count);
    for index in 0..count {
        let entry = 6 + usize::from(index) * 16;
        let size = read_dword(&icon, entry + 8) as usize;
        let offset = read_dword(&icon, entry + 12) as usize;
        let id = index + 1;
        resource(&mut resources, 3, id, &icon[offset..offset + size], 0x1030);
        group.extend(&icon[entry..entry + 12]);
        word(&mut group, id);
    }
    resource(&mut resources, 14, 1, &group, 0x1030);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app-icon.res");
    fs::write(&path, resources).expect("write icon resource");
    for binary in [
        "mph-media-display",
        "mph-media-display-package",
        "mph-projector",
    ] {
        println!("cargo:rustc-link-arg-bin={binary}={}", path.display());
    }
}
