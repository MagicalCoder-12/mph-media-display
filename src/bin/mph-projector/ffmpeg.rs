//! Locate the FFmpeg executable shipped with the application.
//!
//! The app never uses FFmpeg from PATH or from MPH_FFMPEG: every computer must
//! decode video with the exact bundled binary, regardless of what is installed
//! elsewhere on the machine.

use std::path::{Path, PathBuf};

const BUNDLED_EXE: &str = "ffmpeg.exe";

/// Returns the path to the bundled `ffmpeg.exe`, or a user-facing error.
pub fn bundled_ffmpeg() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(BUNDLED_EXE));
            candidates.push(dir.join("ffmpeg").join(BUNDLED_EXE));
            candidates.push(dir.join("bin").join(BUNDLED_EXE));
            // `cargo test` places the test harness in target/<profile>/deps.
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join(BUNDLED_EXE));
                candidates.push(parent.join("ffmpeg").join(BUNDLED_EXE));
            }
        }
    }

    // During development and `cargo test`, the bundled binary lives in the repo.
    if let Some(manifest_dir) = option_env!("CARGO_MANIFEST_DIR") {
        let root = Path::new(manifest_dir);
        candidates.push(root.join("vendor").join("ffmpeg").join(BUNDLED_EXE));
    }

    for path in candidates {
        if path.is_file() {
            return Ok(path);
        }
    }

    Err("Bundled ffmpeg.exe is missing from the application folder. Reinstall MPH media display to restore video playback.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_bundled_ffmpeg() {
        let path = bundled_ffmpeg().expect("bundled ffmpeg.exe should be available");
        assert!(
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(BUNDLED_EXE)),
            "expected {BUNDLED_EXE}, got {}",
            path.display()
        );
        assert!(path.is_file());
    }
}
