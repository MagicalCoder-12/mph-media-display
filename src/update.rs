//! Check the official GitHub release and verify the MSI before launching it.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ring::digest::{digest, SHA256};
use semver::Version;
use serde::Deserialize;

const API: &str = "https://api.github.com/repos/MagicalCoder-12/mph-media-display/releases/latest";
const DOWNLOAD_ROOT: &str =
    "https://github.com/MagicalCoder-12/mph-media-display/releases/download";
const MAX_MSI: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: Version,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn parse_release(release: Release, current: &Version) -> Result<Option<UpdateInfo>, String> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version = Version::parse(
        release
            .tag_name
            .strip_prefix('v')
            .unwrap_or(&release.tag_name),
    )
    .map_err(|_| "The latest release has an invalid version tag.".to_string())?;
    if &version <= current {
        return Ok(None);
    }
    let name = format!("mph-media-display-{version}-x64.msi");
    let expected_url = format!("{DOWNLOAD_ROOT}/{}/{name}", release.tag_name);
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == name)
        .ok_or_else(|| "The latest release has no Windows x64 MSI.".to_string())?;
    if asset.browser_download_url != expected_url || asset.size == 0 || asset.size > MAX_MSI {
        return Err("The release installer URL or size is invalid.".into());
    }
    let hash = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| "The release has no valid SHA-256 digest.".to_string())?;
    Ok(Some(UpdateInfo {
        version,
        url: expected_url,
        sha256: hash.to_ascii_lowercase(),
        size: asset.size,
    }))
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .build()
        .into()
}

pub fn check() -> Result<Option<UpdateInfo>, String> {
    let mut response = agent(30)
        .get(API)
        .header("User-Agent", "MPH-media-display")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Could not check GitHub releases: {e}"))?;
    let body = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let release =
        serde_json::from_str(&body).map_err(|e| format!("Invalid release response: {e}"))?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    parse_release(release, &current)
}

fn sha256_hex(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn download(info: &UpdateInfo) -> Result<PathBuf, String> {
    let mut response = agent(180)
        .get(&info.url)
        .header("User-Agent", "MPH-media-display")
        .call()
        .map_err(|e| format!("Could not download the installer: {e}"))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_MSI)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != info.size || sha256_hex(&bytes) != info.sha256 {
        return Err("Installer verification failed. The file was not saved.".into());
    }
    let path = std::env::temp_dir().join(format!(
        "mph-media-display-{}-{}.msi",
        info.version,
        uuid::Uuid::new_v4()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn launch_installer(path: &Path, info: &UpdateInfo) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() as u64 != info.size || sha256_hex(&bytes) != info.sha256 {
        return Err("The downloaded installer changed. Download it again.".into());
    }
    #[cfg(target_os = "windows")]
    {
        let system_root = std::env::var_os("SystemRoot")
            .ok_or_else(|| "Windows SystemRoot is unavailable.".to_string())?;
        let msiexec = PathBuf::from(system_root)
            .join("System32")
            .join("msiexec.exe");
        std::process::Command::new(msiexec)
            .arg("/i")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Could not start Windows Installer: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    Err("The MSI installer is only available on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str, url: &str, digest: &str) -> Release {
        Release {
            tag_name: format!("v{version}"),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: format!("mph-media-display-{version}-x64.msi"),
                browser_download_url: url.into(),
                size: 123,
                digest: Some(digest.into()),
            }],
        }
    }

    #[test]
    fn accepts_only_new_official_verified_installers() {
        let current = Version::parse("1.0.3").unwrap();
        let url = format!("{DOWNLOAD_ROOT}/v1.0.4/mph-media-display-1.0.4-x64.msi");
        let hash = format!("sha256:{}", "a".repeat(64));
        assert!(parse_release(release("1.0.4", &url, &hash), &current)
            .unwrap()
            .is_some());
        assert!(parse_release(release("1.0.3", &url, &hash), &current)
            .unwrap()
            .is_none());
        assert!(parse_release(
            release("1.0.4", "https://example.com/file.msi", &hash),
            &current
        )
        .is_err());
        assert!(parse_release(release("1.0.4", &url, "bad"), &current).is_err());
    }
}
