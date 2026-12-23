//! Durable pending song saves and a bounded local sync history.
use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};

use crate::{now_iso, to_api_song, ApiError, ApiSong, Song, SongApiClient};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PendingSong {
    pub song: Song,
    pub expected_updated_at: Option<String>,
    pub queued_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at: String,
    pub operation: String,
    pub success: bool,
    pub detail: String,
}

pub fn enqueue(queue: &mut Vec<PendingSong>, song: Song, expected: String) {
    if let Some(pending) = queue.iter_mut().find(|p| p.song.id == song.id) {
        pending.song = song;
    } else {
        queue.push(PendingSong {
            song,
            expected_updated_at: (!expected.trim().is_empty()).then_some(expected),
            queued_at: now_iso(),
        });
    }
}

pub fn send_pending(
    client: &mut SongApiClient,
    pending: &PendingSong,
) -> Result<ApiSong, ApiError> {
    let mut api = to_api_song(&pending.song, None);
    api.expected_updated_at = pending.expected_updated_at.clone();
    if let Some(id) = pending.song.source_id.as_deref() {
        api.id = id.to_owned();
        client.update_song(id, &api)
    } else {
        client.create_song(&api)
    }
}

fn load<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.to_string()),
    }
}

fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    crate::store::atomic_write(path, &text).map_err(|e| e.to_string())
}

pub fn load_queue(dir: &Path) -> Result<Vec<PendingSong>, String> {
    load(&dir.join("sync-outbox.json"))
}
pub fn save_queue(dir: &Path, queue: &Vec<PendingSong>) -> Result<(), String> {
    save(&dir.join("sync-outbox.json"), queue)
}
pub fn load_history(dir: &Path) -> Result<Vec<HistoryEntry>, String> {
    load(&dir.join("sync-history.json"))
}
pub fn record_history(dir: &Path, entry: HistoryEntry) -> Result<(), String> {
    let mut history: Vec<HistoryEntry> = load_history(dir)?;
    history.push(entry);
    if history.len() > 100 {
        history.drain(..history.len() - 100);
    }
    save(&dir.join("sync-history.json"), &history)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_keeps_original_revision_and_latest_edit() {
        let mut queue = Vec::new();
        let mut song = Song::new("Song", "First");
        enqueue(&mut queue, song.clone(), "original".into());
        song.lyrics = "Second".into();
        enqueue(&mut queue, song, "later".into());
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].song.lyrics, "Second");
        assert_eq!(queue[0].expected_updated_at.as_deref(), Some("original"));
    }

    #[test]
    fn queue_and_history_survive_reload_and_preserve_corrupt_data() {
        let dir = std::env::temp_dir().join(format!("mph-sync-test-{}", uuid::Uuid::new_v4()));
        let mut queue = Vec::new();
        enqueue(&mut queue, Song::new("Song", "Lyrics"), "revision".into());
        save_queue(&dir, &queue).unwrap();
        assert_eq!(load_queue(&dir).unwrap(), queue);
        record_history(
            &dir,
            HistoryEntry {
                at: now_iso(),
                operation: "Song save".into(),
                success: false,
                detail: "Offline".into(),
            },
        )
        .unwrap();
        assert_eq!(load_history(&dir).unwrap()[0].detail, "Offline");
        let path = dir.join("sync-outbox.json");
        fs::write(&path, "broken").unwrap();
        assert!(load_queue(&dir).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "broken");
        fs::remove_dir_all(dir).unwrap();
    }
}
