//! Data model. Field names and defaults mirror `ChurchProjector/DataStore.cs`
//! and `SongApiClient.cs` so the Rust core reads the existing JSON files.

use serde::{Deserialize, Serialize};

/// New local identifier in the same hyphenated lowercase form as .NET `Guid`.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// UTC timestamp in a format .NET `DateTime` parses.
pub fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppData {
    pub songs: Vec<Song>,
    pub agenda: Vec<AgendaItem>,
    pub bibles: Vec<BibleTranslation>,
    pub backgrounds: Vec<BackgroundAsset>,
    pub background_preferences: BackgroundPreferences,
    pub sync: AppSyncPreferences,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSyncPreferences {
    pub use_cloud_sync: bool,
    pub auto_check_updates: bool,
}

impl Default for AppSyncPreferences {
    fn default() -> Self {
        Self {
            use_cloud_sync: true,
            auto_check_updates: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct BackgroundAsset {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub file_path: String,
    pub added_at: String,
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl Default for BackgroundAsset {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: String::new(),
            kind: "Image".into(),
            file_path: String::new(),
            added_at: now_iso(),
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

impl BackgroundAsset {
    /// Matches `BackgroundAsset.ToString()` in C#.
    pub fn display_name(&self) -> String {
        format!("[{}] {}", self.kind, self.name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct BackgroundPreferences {
    pub selected_background_id: Option<String>,
    pub background_color_argb: i32,
    pub brightness: i32,
    pub brightness_scale_version: i32,
    pub transition_duration_ms: i32,
    pub aspect_ratio: String,
    pub slide_transition: String,
    pub video_loop: bool,
    pub auto_fit: bool,
    pub logo_path: Option<String>,
    /// When true the slide text is hidden on the projector. Kept outside
    /// BackgroundPreferences so switching backgrounds never re-enables it.
    pub hide_text: bool,
}

impl Default for BackgroundPreferences {
    fn default() -> Self {
        Self {
            selected_background_id: None,
            // ARGB 0xFF162234 stored as a signed 32-bit integer, like C# int.
            background_color_argb: 0xFF16_2234u32 as i32,
            brightness: 50,
            brightness_scale_version: 0,
            transition_duration_ms: 400,
            aspect_ratio: "16:9".into(),
            slide_transition: "Cross fade".into(),
            video_loop: true,
            auto_fit: false,
            logo_path: None,
            hide_text: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub song_language: String,
    pub lyrics: String,
    pub is_choir_practice: bool,
    pub is_christmas_song: bool,
    pub source_id: Option<String>,
    pub owner: String,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            id: new_id(),
            title: String::new(),
            subtitle: None,
            song_language: "Telugu".into(),
            lyrics: String::new(),
            is_choir_practice: false,
            is_christmas_song: false,
            source_id: None,
            owner: "app".into(),
            tags: vec!["Church".into()],
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
}

impl Song {
    pub fn new(title: impl Into<String>, lyrics: impl Into<String>) -> Self {
        let now = now_iso();
        Self {
            title: title.into(),
            lyrics: lyrics.into(),
            created_at: now.clone(),
            updated_at: now,
            ..Self::default()
        }
    }

    pub fn display_name(&self) -> &str {
        &self.title
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct AgendaItem {
    pub id: String,
    pub song_id: Option<String>,
    pub title: String,
    pub lyrics_snapshot: String,
}

impl Default for AgendaItem {
    fn default() -> Self {
        Self {
            id: new_id(),
            song_id: None,
            title: String::new(),
            lyrics_snapshot: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct BibleTranslation {
    #[serde(alias = "id")]
    pub id: String,
    #[serde(alias = "name")]
    pub name: String,
    #[serde(alias = "verses")]
    pub verses: Vec<BibleVerse>,
}

impl Default for BibleTranslation {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: "New Bible".into(),
            verses: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct BibleVerse {
    #[serde(alias = "id")]
    pub id: String,
    #[serde(alias = "book")]
    pub book: String,
    #[serde(alias = "chapter")]
    pub chapter: i32,
    #[serde(alias = "verse")]
    pub verse: i32,
    #[serde(alias = "text")]
    pub text: String,
}

impl Default for BibleVerse {
    fn default() -> Self {
        Self {
            id: new_id(),
            book: "Genesis".into(),
            chapter: 1,
            verse: 1,
            text: String::new(),
        }
    }
}

impl BibleVerse {
    pub fn reference(&self) -> String {
        format!("{} {}:{}", self.book, self.chapter, self.verse)
    }
}

// --- Sync DTOs (shape of the Next.js API) ---

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ApiSong {
    #[serde(rename = "_id", skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub song_language: String,
    pub lyrics: String,
    pub is_choir_practice: bool,
    pub is_christmas_song: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited_by: Option<String>,
    pub tags: Vec<String>,
    pub source: String,
    pub desktop: Option<String>,
    pub owner: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SyncConfig {
    #[serde(alias = "baseUrl")]
    pub base_url: String,
    #[serde(alias = "desktopSecret")]
    pub desktop_secret: String,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            base_url: "https://mph-songs.vercel.app".into(),
            desktop_secret: String::new(),
        }
    }
}
