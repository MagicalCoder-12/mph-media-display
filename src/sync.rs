//! Cloud sync: API client, device pairing tokens, and pure merge helpers.
//! Mirrors `SongApiClient.cs`, `DeviceAuthStore.cs`, and the sync code in
//! `Form1.cs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::identity::{
    is_same_song, lyrics_match, normalize_lyrics, normalize_title, titles_match,
    MIN_LYRICS_MATCH_LEN,
};
use crate::model::{now_iso, ApiSong, AppData, Song};

static TOKEN_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct DeviceAuthState {
    pub base_url: String,
    pub device_id: String,
    pub device_name: String,
    pub access_token: String,
    pub access_token_expires_at: String,
    pub refresh_token: String,
    pub refresh_token_expires_at: String,
}

fn parse_time(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value.trim())
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

impl DeviceAuthState {
    /// True when a non-empty refresh token exists and has not expired.
    pub fn is_paired(&self) -> bool {
        self.is_paired_at(Utc::now())
    }

    pub fn is_paired_at(&self, now: DateTime<Utc>) -> bool {
        !self.refresh_token.trim().is_empty()
            && parse_time(&self.refresh_token_expires_at).is_some_and(|expires| expires > now)
    }
}

pub fn load_device_auth(path: &Path, base_url: &str) -> DeviceAuthState {
    let empty = DeviceAuthState {
        base_url: base_url.to_string(),
        ..Default::default()
    };
    let Ok(text) = fs::read_to_string(path) else {
        return empty;
    };
    let Ok(mut state) = serde_json::from_str::<DeviceAuthState>(&text) else {
        return empty;
    };
    let stored = state.base_url.trim().trim_end_matches('/');
    if !stored.eq_ignore_ascii_case(base_url.trim().trim_end_matches('/')) {
        return empty;
    }
    state.base_url = base_url.to_string();
    state
}

pub fn save_device_auth(path: &Path, state: &DeviceAuthState) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, json);
    }
}

pub fn clear_device_auth(path: &Path) {
    let _ = fs::remove_file(path);
}

pub fn normalize_song_language(language: &str) -> String {
    ["Telugu", "English", "Hindi", "Other"]
        .iter()
        .find(|value| value.eq_ignore_ascii_case(language.trim()))
        .map(|value| value.to_string())
        .unwrap_or_else(|| "Telugu".into())
}

pub fn normalize_song_tags(tags: &[String]) -> Vec<String> {
    let mut normalized: Vec<String> = Vec::new();
    for raw in tags {
        let tag = raw.trim();
        if tag.is_empty() {
            continue;
        }
        let canonical = match tag.to_lowercase().as_str() {
            "church" => "Church".to_string(),
            "youth" => "Youth".to_string(),
            "sundayschool" | "sunday school" => "SundaySchool".to_string(),
            "good friday" => "Good Friday".to_string(),
            _ => tag.to_string(),
        };
        if !normalized
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&canonical))
        {
            normalized.push(canonical);
        }
    }
    normalized
}

/// Converts a local song to the API shape. App-owned songs are always tagged
/// `Church`, like the C# `ToApiSong`.
pub fn to_api_song(song: &Song, edited_by: Option<&str>) -> ApiSong {
    let mut tags = normalize_song_tags(&song.tags);
    if song.owner.eq_ignore_ascii_case("app")
        && !tags.iter().any(|tag| tag.eq_ignore_ascii_case("Church"))
    {
        tags.push("Church".into());
    }
    ApiSong {
        id: String::new(),
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        song_language: normalize_song_language(&song.song_language),
        lyrics: song.lyrics.clone(),
        is_choir_practice: song.is_choir_practice,
        is_christmas_song: song.is_christmas_song,
        edited_by: edited_by
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        tags,
        source: "desktop".into(),
        desktop: Some("true".into()),
        owner: if song.owner.trim().is_empty() {
            "app".into()
        } else {
            song.owner.clone()
        },
        created_at: song.created_at.clone(),
        updated_at: now_iso(),
        expected_updated_at: None,
    }
}

pub fn apply_api_song(target: &mut Song, source: &ApiSong) {
    target.title = source.title.clone();
    target.subtitle = source.subtitle.clone();
    target.song_language = normalize_song_language(&source.song_language);
    target.lyrics = source.lyrics.clone();
    target.is_choir_practice = source.is_choir_practice;
    target.is_christmas_song = source.is_christmas_song;
    target.tags = normalize_song_tags(&source.tags);
    target.source_id = Some(source.id.clone());
    target.owner = if source.owner.trim().is_empty() {
        "web".into()
    } else {
        source.owner.clone()
    };
    if !source.created_at.trim().is_empty() {
        target.created_at = source.created_at.clone();
    }
    target.updated_at = if source.updated_at.trim().is_empty() {
        now_iso()
    } else {
        source.updated_at.clone()
    };
}

pub fn matches_api_song(local: &Song, remote: &ApiSong) -> bool {
    let mut local_tags = normalize_song_tags(&local.tags);
    let mut remote_tags = normalize_song_tags(&remote.tags);
    local_tags.sort_by_key(|tag| tag.to_lowercase());
    remote_tags.sort_by_key(|tag| tag.to_lowercase());
    local.title == remote.title
        && local.subtitle.clone().unwrap_or_default() == remote.subtitle.clone().unwrap_or_default()
        && normalize_song_language(&local.song_language)
            == normalize_song_language(&remote.song_language)
        && local.lyrics == remote.lyrics
        && local.is_choir_practice == remote.is_choir_practice
        && local.is_christmas_song == remote.is_christmas_song
        && local_tags.len() == remote_tags.len()
        && local_tags
            .iter()
            .zip(remote_tags.iter())
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullStats {
    pub pulled: usize,
    pub merged: usize,
    pub updated: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushStats {
    pub failures: Vec<String>,
    pub needs_pairing: bool,
    pub pushed: usize,
    pub linked: usize,
    pub updated: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncSummary {
    pub failures: Vec<String>,
    pub needs_pairing: bool,
    pub removed: usize,
    pub pulled: usize,
    pub merged: usize,
    pub updated: usize,
    pub pushed: usize,
    pub linked: usize,
}

impl SyncSummary {
    pub fn describe(&self) -> String {
        if self.needs_pairing {
            return "Please pair this device to sync.".into();
        }
        let mut parts = Vec::new();
        if self.removed > 0 {
            parts.push(format!("{} removed locally", self.removed));
        }
        if !self.failures.is_empty() {
            parts.push(format!("{} failed", self.failures.len()));
        }
        if self.pulled > 0 {
            parts.push(format!("+{} pulled", self.pulled));
        }
        if self.merged > 0 {
            parts.push(format!("{} merged", self.merged));
        }
        if self.updated > 0 {
            parts.push(format!("{} updated", self.updated));
        }
        if self.pushed > 0 {
            parts.push(format!("+{} pushed", self.pushed));
        }
        if self.linked > 0 {
            parts.push(format!("{} linked", self.linked));
        }
        if parts.is_empty() {
            "Synced".into()
        } else {
            format!("Synced ({})", parts.join(", "))
        }
    }
}

/// Keep songs present on the website and one copy of each complete lyric.
/// Call only after a successful full website fetch and pull_merge.
pub fn prune_local_songs(local: &mut Vec<Song>, remote: &[ApiSong]) -> usize {
    use std::collections::{HashMap, HashSet};
    let ids: HashSet<String> = remote.iter().map(|s| s.id.to_ascii_lowercase()).collect();
    let before = local.len();
    local.retain(|song| {
        song.source_id
            .as_ref()
            .is_some_and(|id| ids.contains(&id.to_ascii_lowercase()))
    });
    let mut keep: HashMap<String, usize> = HashMap::new();
    let mut removed = HashSet::new();
    for (index, song) in local.iter().enumerate() {
        let key = normalize_lyrics(&song.lyrics);
        if key.is_empty() {
            continue;
        }
        if keep.insert(key, index).is_some() {
            removed.insert(index);
        }
    }
    let mut index = 0;
    local.retain(|_| {
        let retain = !removed.contains(&index);
        index += 1;
        retain
    });
    before - local.len()
}

/// Applies remote songs to the local library:
/// match by SourceId, link unlinked local songs by title then lyrics, add new
/// remote songs with a `web` tag, and overwrite matched songs only when the
/// remote owner is `web`.
pub fn pull_merge(local: &mut Vec<Song>, remote: &[ApiSong]) -> PullStats {
    let mut stats = PullStats::default();
    for (index, remote_song) in remote.iter().enumerate() {
        if remote_song.id.trim().is_empty() {
            continue;
        }
        if remote[..index]
            .iter()
            .any(|earlier| earlier.id.eq_ignore_ascii_case(&remote_song.id))
        {
            continue;
        }
        let mut existing = local.iter().position(|song| {
            song.source_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(&remote_song.id))
        });
        if existing.is_none() {
            let linked = local
                .iter()
                .position(|song| {
                    song.source_id.is_none() && titles_match(&song.title, &remote_song.title)
                })
                .or_else(|| {
                    local.iter().position(|song| {
                        song.source_id.is_none() && lyrics_match(&song.lyrics, &remote_song.lyrics)
                    })
                });
            if let Some(index) = linked {
                local[index].source_id = Some(remote_song.id.clone());
                stats.merged += 1;
                existing = Some(index);
            }
        }
        match existing {
            None => {
                let mut imported = Song::default();
                imported.id = crate::model::new_id();
                apply_api_song(&mut imported, remote_song);
                if imported.tags.is_empty() {
                    imported.tags = vec!["web".into()];
                }
                local.push(imported);
                stats.pulled += 1;
            }
            Some(index) => {
                if remote_song.source.eq_ignore_ascii_case("web") {
                    let new_owner = if remote_song.owner.trim().is_empty() {
                        "web"
                    } else {
                        remote_song.owner.as_str()
                    };
                    let song = &mut local[index];
                    if !matches_api_song(song, remote_song) || song.owner != new_owner {
                        apply_api_song(song, remote_song);
                        stats.updated += 1;
                    }
                }
            }
        }
    }
    stats
}

/// Changes made by a push pass. The HTTP calls are passed as closures so the
/// planning logic can be tested without a server.
pub struct PushOutcome {
    pub stats: PushStats,
}

pub fn find_remote_for_local<'a>(local: &Song, remote: &'a [ApiSong]) -> Option<&'a ApiSong> {
    if let Some(source_id) = local.source_id.as_deref() {
        if let Some(found) = remote
            .iter()
            .find(|song| song.id.eq_ignore_ascii_case(source_id))
        {
            return Some(found);
        }
    }
    if local.title.trim().is_empty() {
        return None;
    }
    let wanted_title = normalize_title(&local.title);
    if let Some(found) = remote
        .iter()
        .find(|song| !song.title.trim().is_empty() && normalize_title(&song.title) == wanted_title)
    {
        return Some(found);
    }
    let lyrics_key = normalize_lyrics(&local.lyrics);
    if lyrics_key.chars().count() >= MIN_LYRICS_MATCH_LEN {
        if let Some(found) = remote
            .iter()
            .find(|song| normalize_lyrics(&song.lyrics) == lyrics_key)
        {
            return Some(found);
        }
    }
    None
}

/// A push request passed to the API callback.
pub enum PushRequest<'a> {
    Update(&'a str, &'a ApiSong),
    Create(&'a ApiSong),
}

/// Pushes desktop-owned updates and creates new local songs. The callback
/// performs the API call; errors are collected and do not stop the loop,
/// matching the C# behaviour.
pub fn push_songs(
    local: &mut Vec<Song>,
    remote: &[ApiSong],
    edited_by: Option<&str>,
    call: &mut dyn FnMut(PushRequest<'_>) -> Result<ApiSong, ApiError>,
) -> PushStats {
    let mut stats = PushStats::default();
    let mut linked_this_pass: Vec<(usize, String)> = Vec::new();

    // Updates for linked songs that exist remotely as desktop-owned.
    for (index, song) in local.iter().enumerate() {
        let Some(source_id) = song.source_id.clone() else {
            continue;
        };
        if song.title.trim().is_empty() {
            continue;
        }
        let Some(remote_song) = remote
            .iter()
            .find(|item| item.id.eq_ignore_ascii_case(&source_id))
        else {
            continue;
        };
        if !remote_song.source.eq_ignore_ascii_case("desktop") {
            continue;
        }
        if matches_api_song(song, remote_song) {
            continue;
        }
        let mut api = to_api_song(song, edited_by);
        api.id = source_id.clone();
        match call(PushRequest::Update(&source_id, &api)) {
            Ok(_) => stats.updated += 1,
            Err(ApiError::Unauthorized) => {
                stats.needs_pairing = true;
                return stats;
            }
            Err(error) => stats.failures.push(format!("{}: {error}", song.title)),
        }
        let _ = index;
    }

    // New local songs: link to a remote match, otherwise create.
    let pending: Vec<usize> = local
        .iter()
        .enumerate()
        .filter(|(_, song)| song.source_id.is_none() && !song.title.trim().is_empty())
        .map(|(index, _)| index)
        .collect();
    let mut known_remote: Vec<ApiSong> = remote.to_vec();
    for index in pending {
        let local_song = local[index].clone();
        let mut existing_remote = find_remote_for_local(&local_song, remote)
            .cloned()
            .or_else(|| find_remote_for_local(&local_song, &known_remote).cloned());
        if existing_remote.is_none() {
            for (linked_index, linked_id) in &linked_this_pass {
                let candidate = &local[*linked_index];
                if !linked_id.is_empty()
                    && (titles_match(&candidate.title, &local_song.title)
                        || is_same_song(
                            &candidate.title,
                            &candidate.lyrics,
                            &local_song.title,
                            &local_song.lyrics,
                        ))
                {
                    existing_remote = Some(ApiSong {
                        id: linked_id.clone(),
                        title: candidate.title.clone(),
                        lyrics: candidate.lyrics.clone(),
                        ..Default::default()
                    });
                    break;
                }
            }
        }
        if let Some(found) = existing_remote {
            if !found.id.is_empty() {
                let linked_id = found.id.clone();
                local[index].source_id = Some(linked_id.clone());
                linked_this_pass.push((index, linked_id));
                stats.linked += 1;
                continue;
            }
        }
        let api = to_api_song(&local_song, edited_by);
        match call(PushRequest::Create(&api)) {
            Ok(created) => {
                if !created.id.is_empty() {
                    local[index].source_id = Some(created.id.clone());
                    linked_this_pass.push((index, created.id.clone()));
                    known_remote.push(created);
                    stats.pushed += 1;
                }
            }
            Err(ApiError::Unauthorized) => {
                stats.needs_pairing = true;
                return stats;
            }
            Err(error) => stats
                .failures
                .push(format!("{}: {error}", local_song.title)),
        }
    }
    stats
}

// --- HTTP client ---

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    Network(String),
    Http {
        status: u16,
        message: String,
    },
    Unauthorized,
    Conflict {
        error: String,
        server_song: Option<ApiSong>,
    },
    Duplicate {
        existing_id: String,
        title: String,
    },
    InvalidResponse(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Network(message) => write!(f, "Could not reach the server: {message}"),
            ApiError::Http { status, message } => {
                if message.is_empty() {
                    write!(f, "Server returned HTTP {status}")
                } else {
                    write!(f, "Server returned HTTP {status}: {message}")
                }
            }
            ApiError::Unauthorized => write!(f, "Not paired or pairing expired"),
            ApiError::Conflict { error, .. } => {
                write!(f, "Conflict: {error}")
            }
            ApiError::Duplicate { title, .. } => {
                write!(f, "Duplicate song: this song already exists as \"{title}\"")
            }
            ApiError::InvalidResponse(message) => write!(f, "Invalid server response: {message}"),
        }
    }
}

impl std::error::Error for ApiError {}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SongsResponse {
    success: bool,
    songs: Vec<ApiSong>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CreateResponse {
    #[allow(dead_code)]
    success: bool,
    new_song: Option<ApiSong>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct UpdateResponse {
    #[allow(dead_code)]
    success: bool,
    updated_song: Option<ApiSong>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PairResponse {
    success: bool,
    error: Option<String>,
    device_id: Option<String>,
    access_token: Option<String>,
    access_token_expires_at: String,
    refresh_token: Option<String>,
    refresh_token_expires_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ErrorBody {
    error: Option<String>,
    server_song: Option<ApiSong>,
    duplicate_of: Option<DuplicateRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct DuplicateRef {
    id: Option<String>,
    title: Option<String>,
}

pub struct SongApiClient {
    base_url: String,
    agent: ureq::Agent,
    session: DeviceAuthState,
    device_file: PathBuf,
}

impl SongApiClient {
    pub fn new(base_url: &str, device_file: &Path) -> Self {
        let base_url = base_url.trim().trim_end_matches('/').to_string();
        let session = load_device_auth(device_file, &base_url);
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            .build();
        Self {
            base_url,
            agent: config.into(),
            session,
            device_file: device_file.to_path_buf(),
        }
    }

    pub fn is_paired(&self) -> bool {
        self.session.is_paired()
    }

    pub fn paired_device_name(&self) -> &str {
        &self.session.device_name
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn send_json(
        &self,
        method: ureq::http::Method,
        path: &str,
        body: Option<&impl Serialize>,
        token: Option<&str>,
    ) -> Result<(u16, String), ApiError> {
        let uri = self.url(path);
        let auth = token.map(|token| format!("Bearer {token}"));
        let result = if method == ureq::http::Method::GET {
            let mut request = self.agent.get(&uri).header("Accept", "application/json");
            if let Some(auth) = &auth {
                request = request.header("Authorization", auth);
            }
            request.call()
        } else if method == ureq::http::Method::POST {
            let mut request = self
                .agent
                .post(&uri)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json");
            if let Some(auth) = &auth {
                request = request.header("Authorization", auth);
            }
            match body {
                Some(value) => request.send_json(value),
                None => request.send_empty(),
            }
        } else {
            let mut request = self
                .agent
                .put(&uri)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json");
            if let Some(auth) = &auth {
                request = request.header("Authorization", auth);
            }
            match body {
                Some(value) => request.send_json(value),
                None => request.send_empty(),
            }
        };
        let mut response = result.map_err(|error| ApiError::Network(error.to_string()))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|error| ApiError::Network(error.to_string()))?;
        Ok((status, text))
    }

    fn apply_tokens(&mut self, result: &PairResponse) {
        self.session.base_url = self.base_url.clone();
        if let Some(id) = &result.device_id {
            self.session.device_id = id.clone();
        }
        self.session.access_token = result.access_token.clone().unwrap_or_default();
        self.session.access_token_expires_at = result.access_token_expires_at.clone();
        self.session.refresh_token = result.refresh_token.clone().unwrap_or_default();
        self.session.refresh_token_expires_at = result.refresh_token_expires_at.clone();
    }

    pub fn pair(&mut self, code: &str, device_name: &str) -> Result<(), String> {
        let payload = serde_json::json!({
            "code": code.trim(),
            "deviceName": if device_name.trim().is_empty() { "Windows PC" } else { device_name.trim() },
            "platform": "windows",
        });
        let (status, text) = self
            .send_json(
                ureq::http::Method::POST,
                "/api/auth/pair",
                Some(&payload),
                None,
            )
            .map_err(|error| match error {
                ApiError::Network(message) => format!("Could not reach the server: {message}"),
                other => other.to_string(),
            })?;
        let result: PairResponse = serde_json::from_str(&text)
            .map_err(|error| format!("Invalid server response: {error}"))?;
        if status >= 400 || !result.success {
            return Err(result
                .error
                .unwrap_or_else(|| format!("Pairing failed ({status}).")));
        }
        self.apply_tokens(&result);
        self.session.device_name = if device_name.trim().is_empty() {
            "Windows PC".into()
        } else {
            device_name.trim().to_string()
        };
        save_device_auth(&self.device_file, &self.session);
        Ok(())
    }

    pub fn unpair(&mut self) {
        let refresh_token = self.session.refresh_token.clone();
        self.session = DeviceAuthState {
            base_url: self.base_url.clone(),
            ..Default::default()
        };
        clear_device_auth(&self.device_file);
        if refresh_token.trim().is_empty() {
            return;
        }
        let payload = serde_json::json!({ "refreshToken": refresh_token });
        let _ = self.send_json(
            ureq::http::Method::POST,
            "/api/auth/revoke",
            Some(&payload),
            None,
        );
    }

    fn access_token(&mut self, force_refresh: bool) -> Option<String> {
        if !self.session.is_paired() {
            return None;
        }
        let expires = parse_time(&self.session.access_token_expires_at);
        let still_valid =
            expires.is_some_and(|when| when > Utc::now() + chrono::Duration::seconds(90));
        if !force_refresh && still_valid {
            return Some(self.session.access_token.clone());
        }
        let _guard = TOKEN_LOCK.lock().ok()?;
        // Another caller may have refreshed while we waited.
        let expires = parse_time(&self.session.access_token_expires_at);
        if !force_refresh
            && expires.is_some_and(|when| when > Utc::now() + chrono::Duration::seconds(90))
        {
            return Some(self.session.access_token.clone());
        }
        self.refresh_access_token()
    }

    fn refresh_access_token(&mut self) -> Option<String> {
        let payload = serde_json::json!({ "refreshToken": self.session.refresh_token });
        let (status, text) = match self.send_json(
            ureq::http::Method::POST,
            "/api/auth/refresh",
            Some(&payload),
            None,
        ) {
            Ok(value) => value,
            Err(_) => return None,
        };
        if status == 401 {
            self.session = DeviceAuthState {
                base_url: self.base_url.clone(),
                ..Default::default()
            };
            clear_device_auth(&self.device_file);
            return None;
        }
        let result: PairResponse = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(_) => return None,
        };
        if status >= 400 || !result.success {
            return None;
        }
        self.apply_tokens(&result);
        save_device_auth(&self.device_file, &self.session);
        Some(self.session.access_token.clone())
    }

    pub fn get_all_songs(&self) -> Result<Vec<ApiSong>, ApiError> {
        let (status, text) =
            self.send_json(ureq::http::Method::GET, "/api/songs", None::<&()>, None)?;
        if status >= 400 {
            return Err(ApiError::Http {
                status,
                message: error_message(&text),
            });
        }
        let wrapper: SongsResponse = serde_json::from_str(&text)
            .map_err(|error| ApiError::InvalidResponse(error.to_string()))?;
        if !wrapper.success {
            return Err(ApiError::InvalidResponse(
                "The website did not return a successful song list.".into(),
            ));
        }
        Ok(wrapper.songs)
    }

    pub fn create_song(&mut self, song: &ApiSong) -> Result<ApiSong, ApiError> {
        let token = self.access_token(false);
        let mut response = self.send_json(
            ureq::http::Method::POST,
            "/api/songs",
            Some(song),
            token.as_deref(),
        )?;
        if response.0 == 401 {
            if let Some(refreshed) = self.access_token(true) {
                response = self.send_json(
                    ureq::http::Method::POST,
                    "/api/songs",
                    Some(song),
                    Some(&refreshed),
                )?;
            }
        }
        let (status, text) = response;
        if status == 409 {
            let body: ErrorBody = serde_json::from_str(&text).unwrap_or_default();
            if let Some(duplicate) = body.duplicate_of {
                if let Some(id) = duplicate.id.filter(|id| !id.is_empty()) {
                    return Ok(ApiSong {
                        id,
                        title: duplicate.title.unwrap_or_else(|| song.title.clone()),
                        lyrics: song.lyrics.clone(),
                        ..Default::default()
                    });
                }
                return Err(ApiError::Duplicate {
                    existing_id: String::new(),
                    title: duplicate.title.unwrap_or_else(|| song.title.clone()),
                });
            }
            return Err(ApiError::Conflict {
                error: body.error.unwrap_or_else(|| "Conflict".into()),
                server_song: body.server_song,
            });
        }
        if status == 401 {
            return Err(ApiError::Unauthorized);
        }
        if status >= 400 {
            return Err(ApiError::Http {
                status,
                message: error_message(&text),
            });
        }
        let result: CreateResponse = serde_json::from_str(&text)
            .map_err(|error| ApiError::InvalidResponse(error.to_string()))?;
        result
            .new_song
            .ok_or_else(|| ApiError::InvalidResponse("Server did not return the new song".into()))
    }

    pub fn update_song(&mut self, id: &str, song: &ApiSong) -> Result<ApiSong, ApiError> {
        let token = self.access_token(false);
        let path = format!("/api/songs/{id}");
        let mut response =
            self.send_json(ureq::http::Method::PUT, &path, Some(song), token.as_deref())?;
        if response.0 == 401 {
            if let Some(refreshed) = self.access_token(true) {
                response =
                    self.send_json(ureq::http::Method::PUT, &path, Some(song), Some(&refreshed))?;
            }
        }
        let (status, text) = response;
        if status == 409 {
            let body: ErrorBody = serde_json::from_str(&text).unwrap_or_default();
            if let Some(duplicate) = body.duplicate_of {
                return Err(ApiError::Duplicate {
                    existing_id: duplicate.id.unwrap_or_default(),
                    title: duplicate.title.unwrap_or_else(|| song.title.clone()),
                });
            }
            return Err(ApiError::Conflict {
                error: body.error.unwrap_or_else(|| "Conflict".into()),
                server_song: body.server_song,
            });
        }
        if status == 401 {
            return Err(ApiError::Unauthorized);
        }
        if status >= 400 {
            return Err(ApiError::Http {
                status,
                message: error_message(&text),
            });
        }
        let result: UpdateResponse = serde_json::from_str(&text)
            .map_err(|error| ApiError::InvalidResponse(error.to_string()))?;
        result.updated_song.ok_or_else(|| {
            ApiError::InvalidResponse("Server did not return the updated song".into())
        })
    }

    /// Delete a song using the paired device's access token.
    pub fn delete_song(&mut self, id: &str) -> Result<(), ApiError> {
        let token = self.access_token(false).ok_or(ApiError::Unauthorized)?;
        let body = serde_json::json!({ "id": id });
        let mut response = self.send_json(
            ureq::http::Method::POST,
            "/api/songs/desktop-delete",
            Some(&body),
            Some(&token),
        )?;
        if response.0 == 401 {
            let token = self.access_token(true).ok_or(ApiError::Unauthorized)?;
            response = self.send_json(
                ureq::http::Method::POST,
                "/api/songs/desktop-delete",
                Some(&body),
                Some(&token),
            )?;
        }
        let (status, text) = response;
        if status == 401 || status == 403 {
            return Err(ApiError::Unauthorized);
        }
        if !(200..300).contains(&status) {
            return Err(ApiError::Http {
                status,
                message: error_message(&text),
            });
        }
        let body: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| ApiError::InvalidResponse(error.to_string()))?;
        if body.get("success").and_then(|value| value.as_bool()) != Some(true) {
            return Err(ApiError::InvalidResponse(
                "Deletion was not confirmed".into(),
            ));
        }
        Ok(())
    }

    /// Pulls web changes, then pushes local changes. The caller persists the
    /// library after this returns.
    pub fn sync_library(
        &mut self,
        data: &mut AppData,
        edited_by: Option<&str>,
    ) -> Result<SyncSummary, ApiError> {
        let remote = self.get_all_songs()?;
        let pulled = pull_merge(&mut data.songs, &remote);
        let removed = prune_local_songs(&mut data.songs, &remote);
        let remote_after_pull = match self.get_all_songs() {
            Ok(songs) => songs,
            Err(_) => remote,
        };
        let pushed = push_songs(
            &mut data.songs,
            &remote_after_pull,
            edited_by,
            &mut |request| match request {
                PushRequest::Update(id, api) => self.update_song(id, api),
                PushRequest::Create(api) => self.create_song(api),
            },
        );
        Ok(SyncSummary {
            removed,
            needs_pairing: pushed.needs_pairing,
            failures: pushed.failures,
            pulled: pulled.pulled,
            merged: pulled.merged,
            updated: pulled.updated + pushed.updated,
            pushed: pushed.pushed,
            linked: pushed.linked,
        })
    }
}

fn error_message(text: &str) -> String {
    serde_json::from_str::<ErrorBody>(text)
        .ok()
        .and_then(|body| body.error)
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_default()
}

#[cfg(test)]
mod pairing_tests {
    use super::*;

    #[test]
    fn expired_pairing_stops_remaining_pushes() {
        let mut songs = vec![Song::new("First", "One"), Song::new("Second", "Two")];
        let mut calls = 0;
        let stats = push_songs(&mut songs, &[], None, &mut |_| {
            calls += 1;
            Err(ApiError::Unauthorized)
        });
        assert_eq!(calls, 1);
        assert!(stats.needs_pairing);
        assert_eq!(
            SyncSummary {
                needs_pairing: true,
                ..Default::default()
            }
            .describe(),
            "Please pair this device to sync."
        );
    }

    #[test]
    fn summary_keeps_error_details_out_of_notifications() {
        let summary = SyncSummary {
            failures: vec!["First: error".into(), "Second: error".into()],
            ..Default::default()
        };
        assert_eq!(summary.describe(), "Synced (2 failed)");
    }
}
