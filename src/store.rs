//! Persistence. Reads and writes the same files as `LocalDataStore.cs`:
//! `library.json`, the `agenda.json` sidecar, `syncconfig.json`, and the
//! background/logo folders.

use std::fmt;
use std::fs;
use std::io;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::model::{
    new_id, now_iso, AppData, BackgroundAsset, BibleTranslation, BibleVerse, SyncConfig,
};

#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    Json(serde_json::Error),
    InvalidData(String),
    NotFound(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "I/O error: {e}"),
            StoreError::Json(e) => write!(f, "Invalid JSON: {e}"),
            StoreError::InvalidData(message) => write!(f, "{message}"),
            StoreError::NotFound(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// Compare media by content, including files with different names.
pub fn media_files_equal(a: &Path, b: &Path) -> io::Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    let mut left = fs::File::open(a)?;
    let mut right = fs::File::open(b)?;
    let mut x = [0u8; 65536];
    let mut y = [0u8; 65536];
    loop {
        let n = left.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        right.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// Remove duplicate library entries while leaving the underlying files intact.
pub fn deduplicate_backgrounds(
    assets: &mut Vec<BackgroundAsset>,
) -> std::collections::HashMap<String, String> {
    let mut aliases = std::collections::HashMap::new();
    let mut unique: Vec<BackgroundAsset> = Vec::new();
    for asset in assets.drain(..) {
        let duplicate = unique.iter().find(|other| {
            other.kind.eq_ignore_ascii_case(&asset.kind)
                && media_files_equal(Path::new(&other.file_path), Path::new(&asset.file_path))
                    .unwrap_or(false)
        });
        if let Some(other) = duplicate {
            aliases.insert(asset.id, other.id.clone());
        } else {
            unique.push(asset);
        }
    }
    *assets = unique;
    aliases
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        StoreError::Io(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        StoreError::Json(error)
    }
}

#[derive(Debug, Clone)]
pub struct StorePaths {
    /// `%LOCALAPPDATA%\MPH Songs` — library, agenda sidecar, sync config, crash log.
    pub local_data_dir: PathBuf,
    /// `%APPDATA%\MPH_projector` — images, videos, logos, Bible DB.
    pub app_data_dir: PathBuf,
    /// Folder that contains `Assets/Logo.jpg`.
    pub assets_base_dir: PathBuf,
}

impl StorePaths {
    pub fn from_env() -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("MPH Songs");
        let roaming = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("MPH_projector");
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            local_data_dir: local,
            app_data_dir: roaming,
            assets_base_dir: base,
        }
    }

    pub fn library_file(&self) -> PathBuf {
        self.local_data_dir.join("library.json")
    }
    pub fn agenda_file(&self) -> PathBuf {
        self.local_data_dir.join("agenda.json")
    }
    pub fn sync_config_file(&self) -> PathBuf {
        self.local_data_dir.join("syncconfig.json")
    }
    pub fn device_file(&self) -> PathBuf {
        self.local_data_dir.join("device.json")
    }
    pub fn images_dir(&self) -> PathBuf {
        self.app_data_dir.join("images")
    }
    pub fn videos_dir(&self) -> PathBuf {
        self.app_data_dir.join("videos")
    }
    pub fn logos_dir(&self) -> PathBuf {
        self.app_data_dir.join("logos")
    }
    pub fn background_folder(&self, kind: &str) -> PathBuf {
        if kind == "Video" {
            self.videos_dir()
        } else {
            self.images_dir()
        }
    }
}

const IMAGE_EXTENSIONS: &[&str] = &[".jpg", ".jpeg", ".png", ".bmp", ".gif"];
const VIDEO_EXTENSIONS: &[&str] = &[".mp4", ".wmv", ".avi", ".mov", ".m4v"];

pub struct LocalDataStore {
    pub paths: StorePaths,
}

impl LocalDataStore {
    pub fn new(paths: StorePaths) -> Self {
        Self { paths }
    }

    pub fn from_env() -> Self {
        Self::new(StorePaths::from_env())
    }

    /// Loads `library.json`, then overrides the agenda from `agenda.json` when
    /// that sidecar is valid. Any read or parse failure returns empty data,
    /// matching the C# behaviour.
    pub fn load(&self) -> AppData {
        let mut data = fs::read_to_string(self.paths.library_file())
            .ok()
            .and_then(|text| serde_json::from_str::<AppData>(&text).ok())
            .unwrap_or_default();

        if let Ok(text) = fs::read_to_string(self.paths.agenda_file()) {
            if let Ok(agenda) = serde_json::from_str(&text) {
                data.agenda = agenda;
            }
        }
        data
    }

    /// Load without hiding damaged or inaccessible data.
    pub fn load_checked(&self) -> Result<AppData, StoreError> {
        let mut data = match fs::read_to_string(self.paths.library_file()) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => AppData::default(),
            Err(e) => return Err(e.into()),
        };
        match fs::read_to_string(self.paths.agenda_file()) {
            Ok(text) => data.agenda = serde_json::from_str(&text)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        Ok(data)
    }

    pub fn save(&self, data: &AppData) -> Result<(), StoreError> {
        let json = serde_json::to_string_pretty(data)?;
        // Never overwrite a library or agenda that cannot be read safely.
        self.load_checked()?;
        atomic_write(&self.paths.library_file(), &json)?;
        Ok(())
    }

    pub fn save_agenda(&self, agenda: &[crate::model::AgendaItem]) -> Result<(), StoreError> {
        self.load_checked()?;
        let json = serde_json::to_string_pretty(agenda)?;
        atomic_write(&self.paths.agenda_file(), &json)?;
        Ok(())
    }

    pub fn serialize(data: &AppData) -> Result<String, StoreError> {
        Ok(serde_json::to_string_pretty(data)?)
    }

    pub fn deserialize(json: &str) -> Result<AppData, StoreError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn load_sync_config(&self) -> SyncConfig {
        let path = self.paths.sync_config_file();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(mut config) = serde_json::from_str::<SyncConfig>(&text) {
                let base = config.base_url.trim().trim_end_matches('/').to_string();
                config.base_url = if base.is_empty() {
                    "https://mph-songs.vercel.app".into()
                } else {
                    base
                };
                config.desktop_secret = config.desktop_secret.trim().to_string();
                return config;
            }
        }
        let created = SyncConfig::default();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&created) {
            let _ = fs::write(&path, json);
        }
        created
    }

    pub fn ensure_default_logo(&self) -> String {
        let destination = self.paths.logos_dir().join("Logo.jpg");
        if destination.exists() {
            return destination.to_string_lossy().to_string();
        }
        let source = self.paths.assets_base_dir.join("Assets").join("Logo.jpg");
        if !source.exists() {
            return String::new();
        }
        if fs::create_dir_all(self.paths.logos_dir()).is_err() {
            return String::new();
        }
        if fs::copy(&source, &destination).is_err() {
            return String::new();
        }
        destination.to_string_lossy().to_string()
    }

    pub fn import_logo(&self, source: &Path) -> String {
        if !source.is_file() {
            return String::new();
        }
        if fs::create_dir_all(self.paths.logos_dir()).is_err() {
            return String::new();
        }
        let extension = source
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let destination =
            self.paths
                .logos_dir()
                .join(format!("{}{}", new_id().replace('-', ""), extension));
        match fs::copy(source, &destination) {
            Ok(_) => destination.to_string_lossy().to_string(),
            Err(_) => String::new(),
        }
    }

    /// Imports a JSON Bible. `.vpc` (encrypted VideoPsalm package) is rejected.
    /// SQLite `.db` import is a later subsystem.
    pub fn import_bible(&self, path: &Path) -> Result<BibleTranslation, StoreError> {
        if path
            .extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("vpc"))
        {
            return Err(StoreError::InvalidData(
                "This VideoPsalm VPC package is encrypted. Export or obtain the Bible as an unprotected JSON file before importing it into MPH Songs.".into(),
            ));
        }
        let text = fs::read_to_string(path)?;
        let mut bible: BibleTranslation = serde_json::from_str(&text).map_err(|e| {
            StoreError::InvalidData(format!(
                "The file does not contain a Bible translation: {e}"
            ))
        })?;
        bible.id = new_id();
        if bible.name.trim().is_empty() {
            bible.name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
        } else {
            bible.name = bible.name.trim().to_string();
        }
        for verse in &mut bible.verses {
            verse.id = new_id();
        }
        Ok(bible)
    }

    /// Imports a VideoPsalm SQLite Bible database read-only. Queries
    /// `configuration(title, booknames)` and `words(word, bookNum, chNum, verseNum)`
    /// like `DataStore.ImportSqliteBible`.
    pub fn import_sqlite_bible(&self, path: &Path) -> Result<BibleTranslation, StoreError> {
        if !path.is_file() {
            return Err(StoreError::NotFound(
                "The selected Bible database was not found.".into(),
            ));
        }
        let connection = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|error| {
            StoreError::InvalidData(format!("The Bible database could not be opened: {error}"))
        })?;

        let (title, raw_book_names): (Option<String>, Option<String>) = connection
            .query_row(
                "SELECT title, booknames FROM configuration LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| {
                StoreError::InvalidData(format!(
                    "The database has no Bible configuration record: {error}"
                ))
            })?;
        let fallback_name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let title = title
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| fallback_name.clone());
        let wrapped = format!("[{}]", raw_book_names.unwrap_or_default());
        let book_names: Vec<String> = serde_json::from_str(&wrapped).map_err(|error| {
            StoreError::InvalidData(format!("The database has no usable book names: {error}"))
        })?;
        if book_names.is_empty() {
            return Err(StoreError::InvalidData(
                "The database has no usable book names.".into(),
            ));
        }

        let mut statement = connection
            .prepare("SELECT word, bookNum, chNum, verseNum FROM words ORDER BY bookNum, chNum, verseNum")
            .map_err(|error| StoreError::InvalidData(format!("The database has no readable verses: {error}")))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(|error| {
                StoreError::InvalidData(format!("The database has no readable verses: {error}"))
            })?;
        let mut verses = Vec::new();
        for row in rows {
            let (word, book_number, chapter, verse) = row.map_err(|error| {
                StoreError::InvalidData(format!("Could not read a verse: {error}"))
            })?;
            if book_number < 1 || book_number as usize > book_names.len() {
                continue;
            }
            verses.push(BibleVerse {
                id: new_id(),
                book: book_names[(book_number - 1) as usize].clone(),
                chapter: chapter as i32,
                verse: verse as i32,
                text: word.unwrap_or_default(),
            });
        }
        if verses.is_empty() {
            return Err(StoreError::InvalidData(
                "The database did not contain readable Bible verses.".into(),
            ));
        }
        Ok(BibleTranslation {
            id: new_id(),
            name: if title.trim().is_empty() {
                fallback_name
            } else {
                title
            },
            verses,
        })
    }

    pub fn import_background(
        &self,
        path: &Path,
        kind: &str,
    ) -> Result<BackgroundAsset, StoreError> {
        if !path.is_file() {
            return Err(StoreError::NotFound(format!(
                "The selected background file was not found: {}",
                path.display()
            )));
        }
        let extension = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        let allowed = if kind == "Video" {
            VIDEO_EXTENSIONS
        } else {
            IMAGE_EXTENSIONS
        };
        if !allowed.contains(&extension.as_str()) {
            return Err(StoreError::InvalidData(if kind == "Video" {
                "Choose a supported video file.".into()
            } else {
                "Choose a supported image file.".into()
            }));
        }
        let destination_dir = self.paths.background_folder(kind);
        fs::create_dir_all(&destination_dir)?;
        for entry in fs::read_dir(&destination_dir)? {
            let existing = entry?.path();
            if existing.is_file() && media_files_equal(path, &existing).unwrap_or(false) {
                return Err(StoreError::InvalidData(
                    "This media already exists in the library.".into(),
                ));
            }
        }
        let source = fs::canonicalize(path)?;
        let destination = if source.parent() == Some(destination_dir.as_path()) {
            fs::canonicalize(&destination_dir)?.join(path.file_name().unwrap_or_default())
        } else {
            destination_dir.join(format!("{}{}", new_id().replace('-', ""), extension))
        };
        let same = source == destination
            || source
                .to_string_lossy()
                .eq_ignore_ascii_case(&destination.to_string_lossy());
        if !same {
            fs::copy(&source, &destination)?;
        }
        Ok(BackgroundAsset {
            id: new_id(),
            name: path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            kind: kind.to_string(),
            file_path: destination.to_string_lossy().to_string(),
            added_at: now_iso(),
            ..BackgroundAsset::default()
        })
    }

    /// Scans the image and video folders, like `DiscoverBackgroundAssets`.
    pub fn discover_background_assets(&self) -> Vec<BackgroundAsset> {
        let mut out = Vec::new();
        for (dir, kind, extensions) in [
            (self.paths.images_dir(), "Image", IMAGE_EXTENSIONS),
            (self.paths.videos_dir(), "Video", VIDEO_EXTENSIONS),
        ] {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let extension = path
                    .extension()
                    .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
                    .unwrap_or_default();
                if !extensions.contains(&extension.as_str()) {
                    continue;
                }
                out.push(BackgroundAsset {
                    id: new_id(),
                    name: path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    kind: kind.to_string(),
                    file_path: path.to_string_lossy().to_string(),
                    added_at: now_iso(),
                    ..BackgroundAsset::default()
                });
            }
        }
        out
    }
}

pub(crate) fn atomic_write(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = (|| -> io::Result<()> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if path.exists() {
            fs::copy(path, path.with_extension("json.bak"))?;
        }
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Convenience: a Bible translation from raw verse tuples (tests and seeds).
pub fn bible_from_verses(name: &str, verses: &[(&str, i32, i32, &str)]) -> BibleTranslation {
    BibleTranslation {
        id: new_id(),
        name: name.to_string(),
        verses: verses
            .iter()
            .map(|(book, chapter, verse, text)| BibleVerse {
                id: new_id(),
                book: (*book).to_string(),
                chapter: *chapter,
                verse: *verse,
                text: (*text).to_string(),
            })
            .collect(),
    }
}
