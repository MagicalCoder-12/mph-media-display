//! `.mphbundle` backup archives: a ZIP with `library.json` and a `media/`
//! folder. Matches `Form1.Library.cs` so bundles move between the C# and Rust
//! apps.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::model::AppData;
use crate::store::{LocalDataStore, StoreError};

fn extension_of(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default()
}

const MAX_LIBRARY_BYTES: u64 = 128 * 1024 * 1024;
const MAX_MEDIA_BYTES: u64 = 512 * 1024 * 1024;
const MAX_BUNDLE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

fn valid_media_name(name: &str) -> bool {
    name.starts_with("media/")
        && name.split('/').count() == 2
        && !name.contains("..")
        && !name.contains('\\')
        && !name.contains(':')
}

fn copy_media(entry: &mut impl Read, destination: &Path, size: u64) -> Result<(), StoreError> {
    if size > MAX_MEDIA_BYTES {
        return Err(StoreError::InvalidData(
            "Bundle media exceeds the size limit.".into(),
        ));
    }
    let mut file = File::create(destination)?;
    let count = std::io::copy(&mut entry.take(MAX_MEDIA_BYTES + 1), &mut file)?;
    if count > MAX_MEDIA_BYTES || count != size {
        return Err(StoreError::InvalidData("Invalid bundle media size.".into()));
    }
    Ok(())
}

fn zip_error(error: zip::result::ZipError) -> StoreError {
    StoreError::InvalidData(format!("This bundle could not be read: {error}"))
}

/// Writes a bundle that contains the library JSON plus copies of every
/// existing background and the logo file. Asset paths inside the JSON point at
/// `media/...`, like the C# exporter.
pub fn export_bundle(data: &AppData, destination: &Path) -> Result<(), StoreError> {
    if let Some(parent) = destination.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let file = File::create(destination)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(1));

    let mut clone = data.clone();
    for asset in &mut clone.backgrounds {
        if asset.file_path.trim().is_empty() || !Path::new(&asset.file_path).is_file() {
            continue;
        }
        let extension = extension_of(&asset.file_path);
        let name = format!("media/{}{}", asset.id.replace('-', ""), extension);
        zip.start_file(&name, options).map_err(zip_error)?;
        std::io::copy(&mut File::open(&asset.file_path)?, &mut zip)?;
        asset.file_path = name;
    }
    if let Some(logo) = clone.background_preferences.logo_path.clone() {
        if !logo.trim().is_empty() && Path::new(&logo).is_file() {
            let name = format!("media/logo{}", extension_of(&logo));
            zip.start_file(&name, options).map_err(zip_error)?;
            std::io::copy(&mut File::open(&logo)?, &mut zip)?;
            clone.background_preferences.logo_path = Some(name);
        }
    }

    let json = serde_json::to_string_pretty(&clone)?;
    zip.start_file("library.json", options).map_err(zip_error)?;
    zip.write_all(json.as_bytes())?;
    zip.finish().map_err(zip_error)?;
    Ok(())
}

/// Reads a bundle and stores its media into the local folders, returning the
/// library data with fresh local asset paths. Only `library.json` and the
/// referenced `media/...` entries are read from the archive.
pub fn import_bundle(path: &Path, store: &LocalDataStore) -> Result<AppData, StoreError> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file).map_err(zip_error)?;

    if archive.len() > 100_000 {
        return Err(StoreError::InvalidData("Too many bundle entries.".into()));
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        total = total
            .checked_add(archive.by_index(i).map_err(zip_error)?.size())
            .ok_or_else(|| StoreError::InvalidData("Bundle is too large.".into()))?;
        if total > MAX_BUNDLE_BYTES {
            return Err(StoreError::InvalidData(
                "Bundle exceeds the size limit.".into(),
            ));
        }
    }
    let mut json = String::new();
    let library = archive.by_name("library.json").map_err(|_| {
        StoreError::InvalidData("This bundle does not contain a readable library.".into())
    })?;
    if library.size() > MAX_LIBRARY_BYTES {
        return Err(StoreError::InvalidData(
            "Bundle library exceeds the size limit.".into(),
        ));
    }
    library
        .take(MAX_LIBRARY_BYTES + 1)
        .read_to_string(&mut json)?;
    if json.len() as u64 > MAX_LIBRARY_BYTES {
        return Err(StoreError::InvalidData(
            "Bundle library exceeds the size limit.".into(),
        ));
    }
    let mut incoming: AppData = serde_json::from_str(&json).map_err(|e| {
        StoreError::InvalidData(format!(
            "This bundle does not contain a readable library: {e}"
        ))
    })?;

    let temp = std::env::temp_dir().join(format!("mph_import_{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir_all(&temp)?;
    let result = import_media(&mut archive, &mut incoming, store, &temp);
    let _ = fs::remove_dir_all(&temp);
    result?;
    Ok(incoming)
}

fn import_media(
    archive: &mut ZipArchive<File>,
    incoming: &mut AppData,
    store: &LocalDataStore,
    temp: &Path,
) -> Result<(), StoreError> {
    for (index, asset) in incoming.backgrounds.iter_mut().enumerate() {
        let entry_name = asset.file_path.replace('\\', "/");
        if entry_name.is_empty() {
            continue;
        }
        if !valid_media_name(&entry_name) {
            return Err(StoreError::InvalidData("Invalid bundle media path.".into()));
        }
        let mut entry = archive.by_name(&entry_name).map_err(zip_error)?;
        let size = entry.size();
        let kind = if asset.kind.eq_ignore_ascii_case("Video") {
            "Video"
        } else {
            "Image"
        };
        let temp_file: PathBuf = temp.join(format!("media_{index}{}", extension_of(&entry_name)));
        copy_media(&mut entry, &temp_file, size)?;
        let imported = store.import_background(&temp_file, kind)?;
        asset.file_path = imported.file_path;
        // Keep the original ID so selected background references remain valid.
    }

    if let Some(logo) = incoming.background_preferences.logo_path.clone() {
        let entry_name = logo.replace('\\', "/");
        if !entry_name.is_empty() {
            if !valid_media_name(&entry_name) {
                return Err(StoreError::InvalidData("Invalid bundle logo path.".into()));
            }
            let mut entry = archive.by_name(&entry_name).map_err(zip_error)?;
            let size = entry.size();
            let temp_file = temp.join(format!("logo{}", extension_of(&entry_name)));
            copy_media(&mut entry, &temp_file, size)?;
            let imported = store.import_logo(&temp_file);
            if imported.is_empty() {
                return Err(StoreError::InvalidData(
                    "Could not import bundle logo.".into(),
                ));
            }
            incoming.background_preferences.logo_path = Some(imported);
        }
    }
    Ok(())
}
