use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use chrono::{Duration, Utc};
use mph_core::*;

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mph_test_{label}_{}",
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn test_store(root: &PathBuf) -> LocalDataStore {
    LocalDataStore::new(StorePaths {
        local_data_dir: root.join("local"),
        app_data_dir: root.join("roaming"),
        assets_base_dir: root.clone(),
    })
}

#[test]
fn sqlite_bible_import_reads_videopsalm_schema() {
    let root = temp_dir("sqlite");
    let path = root.join("bible.db");
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE configuration (title TEXT, booknames TEXT);
                 CREATE TABLE words (word TEXT, bookNum INTEGER, chNum INTEGER, verseNum INTEGER);
                 INSERT INTO configuration VALUES ('Telugu Test', '\"Genesis\",\"Exodus\"');
                 INSERT INTO words VALUES ('In the beginning', 1, 1, 1);
                 INSERT INTO words VALUES ('Let there be light', 1, 1, 3);
                 INSERT INTO words VALUES ('Now these are the names', 2, 1, 1);
                 INSERT INTO words VALUES ('Ignored book', 9, 1, 1);",
            )
            .unwrap();
    }
    let store = test_store(&root);
    let bible = store.import_sqlite_bible(&path).unwrap();
    assert_eq!(bible.name, "Telugu Test");
    assert_eq!(bible.verses.len(), 3);
    assert_eq!(bible.verses[0].book, "Genesis");
    assert_eq!(bible.verses[0].chapter, 1);
    assert_eq!(bible.verses[0].verse, 1);
    assert_eq!(bible.verses[0].text, "In the beginning");
    assert_eq!(bible.verses[2].book, "Exodus");
    assert!(bible.verses.iter().all(|verse| !verse.id.is_empty()));

    let missing = store.import_sqlite_bible(&root.join("missing.db"));
    assert!(matches!(missing, Err(StoreError::NotFound(_))));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn bundle_round_trip_copies_media_and_restores_paths() {
    let root = temp_dir("bundle");
    let source_store = test_store(&root.join("source"));
    let image = root.join("sky.png");
    image::save_buffer(&image, &[10, 20, 30, 255], 1, 1, image::ColorType::Rgba8).unwrap();
    let asset = source_store.import_background(&image, "Image").unwrap();
    let logo = root.join("logo.png");
    image::save_buffer(&logo, &[255, 255, 255, 255], 1, 1, image::ColorType::Rgba8).unwrap();
    let logo_path = source_store.import_logo(&logo);

    let mut data = AppData::default();
    data.songs
        .push(Song::new("Song one", "Line one\n\nLine two"));
    data.backgrounds.push(asset.clone());
    data.background_preferences.selected_background_id = Some(asset.id.clone());
    data.background_preferences.logo_path = Some(logo_path.clone());
    data.agenda.push(AgendaItem {
        id: new_id(),
        song_id: None,
        title: "Song one".into(),
        lyrics_snapshot: "Line one\n\nLine two".into(),
    });

    let bundle = root.join("backup.mphbundle");
    export_bundle(&data, &bundle).unwrap();
    assert!(bundle.is_file());

    let target_store = test_store(&root.join("target"));
    let imported = import_bundle(&bundle, &target_store).unwrap();
    assert_eq!(imported.songs.len(), 1);
    assert_eq!(imported.agenda.len(), 1);
    assert_eq!(imported.backgrounds.len(), 1);
    assert_ne!(imported.backgrounds[0].file_path, asset.file_path);
    assert!(PathBuf::from(&imported.backgrounds[0].file_path).is_file());
    let imported_logo = imported.background_preferences.logo_path.clone().unwrap();
    assert!(PathBuf::from(&imported_logo).is_file());

    // A broken archive gives a readable error, not a panic.
    let bad = root.join("bad.mphbundle");
    fs::write(&bad, b"not a zip").unwrap();
    assert!(import_bundle(&bad, &target_store).is_err());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn sqlite_import_rejects_empty_database() {
    let root = temp_dir("sqlite_empty");
    let path = root.join("empty.db");
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE configuration (title TEXT, booknames TEXT);
                 CREATE TABLE words (word TEXT, bookNum INTEGER, chNum INTEGER, verseNum INTEGER);
                 INSERT INTO configuration VALUES ('Empty', '\"Genesis\"');",
            )
            .unwrap();
    }
    let store = test_store(&root);
    let result = store.import_sqlite_bible(&path);
    assert!(matches!(result, Err(StoreError::InvalidData(_))));
    let _ = fs::remove_dir_all(root);
}

fn remote_song(id: &str, title: &str, source: &str) -> ApiSong {
    ApiSong {
        id: id.into(),
        title: title.into(),
        lyrics: format!("lyrics for {title}"),
        song_language: "Telugu".into(),
        tags: vec!["Church".into()],
        source: source.into(),
        owner: if source == "web" {
            "web".into()
        } else {
            "app".into()
        },
        ..Default::default()
    }
}

#[test]
fn pull_merge_links_and_owner_rules() {
    let mut local = vec![Song::new("  Amazing Grace ", "lyrics for Amazing Grace")];
    let remote = vec![
        remote_song("web1", "Amazing Grace", "web"),
        remote_song("web2", "Brand New", "web"),
    ];
    let stats = pull_merge(&mut local, &remote);
    assert_eq!(stats.merged, 1);
    assert_eq!(stats.pulled, 1);
    assert_eq!(local[0].source_id.as_deref(), Some("web1"));
    assert_eq!(local[1].title, "Brand New");
    assert_eq!(local[1].tags, vec!["Church"]);

    // A desktop-owned remote song must not overwrite the local copy.
    let mut local = vec![Song::new("Local title", "local lyrics")];
    local[0].source_id = Some("desk1".into());
    local[0].lyrics = "edited locally".into();
    let remote = vec![ApiSong {
        id: "desk1".into(),
        title: "Remote title".into(),
        lyrics: "old".into(),
        source: "desktop".into(),
        owner: "app".into(),
        ..Default::default()
    }];
    let stats = pull_merge(&mut local, &remote);
    assert_eq!(stats.updated, 0);
    assert_eq!(local[0].lyrics, "edited locally");

    // Web-owned remote changes replace fields for a linked song.
    local[0].source_id = Some("web3".into());
    let remote = vec![ApiSong {
        id: "web3".into(),
        title: "Web title".into(),
        lyrics: "web lyrics".into(),
        source: "web".into(),
        owner: "web".into(),
        ..Default::default()
    }];
    let stats = pull_merge(&mut local, &remote);
    assert_eq!(stats.updated, 1);
    assert_eq!(local[0].title, "Web title");
    assert_eq!(local[0].owner, "web");
}

#[test]
fn push_songs_links_by_title_then_creates() {
    let mut local = vec![
        Song::new("Existing Song", "words one"),
        Song::new("Fresh Song", "words two"),
    ];
    let remote = vec![remote_song("remote-existing", "existing song", "web")];
    let mut calls: Vec<String> = Vec::new();
    let stats = push_songs(
        &mut local,
        &remote,
        Some("tester"),
        &mut |request| match request {
            PushRequest::Update(id, _) => panic!("unexpected update {id}"),
            PushRequest::Create(api) => {
                calls.push(api.title.clone());
                assert_eq!(api.edited_by.as_deref(), Some("tester"));
                Ok(ApiSong {
                    id: "created-1".into(),
                    title: api.title.clone(),
                    ..Default::default()
                })
            }
        },
    );
    assert_eq!(stats.linked, 1);
    assert_eq!(stats.pushed, 1);
    assert_eq!(local[0].source_id.as_deref(), Some("remote-existing"));
    assert_eq!(local[1].source_id.as_deref(), Some("created-1"));
    assert_eq!(calls, vec!["Fresh Song"]);

    // A second pass does not send the same song again.
    let mut calls = 0;
    let stats = push_songs(&mut local, &remote, None, &mut |_| {
        calls += 1;
        unreachable!()
    });
    assert_eq!(stats, PushStats::default());
    assert_eq!(calls, 0);
}

// --- Mock HTTP server for the API client ---

struct MockServer {
    base_url: String,
    requests: Arc<Mutex<Vec<String>>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockServer {
    fn start(responses: Vec<(u16, String)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = requests.clone();
        let handle = thread::spawn(move || {
            for (status, body) in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut raw = Vec::new();
                let mut buffer = [0u8; 4096];
                let mut header_end = None;
                while header_end.is_none() {
                    let count = stream.read(&mut buffer).unwrap_or(0);
                    if count == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buffer[..count]);
                    header_end = raw.windows(4).position(|w| w == b"\r\n\r\n");
                }
                let end = header_end.map(|index| index + 4).unwrap_or(raw.len());
                let headers = String::from_utf8_lossy(&raw[..end]).to_string();
                let content_length = headers
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        if name.eq_ignore_ascii_case("content-length") {
                            value.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                while raw.len() < end + content_length {
                    let count = stream.read(&mut buffer).unwrap_or(0);
                    if count == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buffer[..count]);
                }
                let request_text = String::from_utf8_lossy(&raw).to_string();
                recorded.lock().unwrap().push(request_text);

                let reason = match status {
                    200 => "OK",
                    401 => "Unauthorized",
                    409 => "Conflict",
                    _ => "Error",
                };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.as_bytes().len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        Self {
            base_url: format!("http://127.0.0.1:{}", addr.port()),
            requests,
            handle: Some(handle),
        }
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        let _ =
            std::net::TcpStream::connect(self.base_url.trim_start_matches("http://").to_string());
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn client_deletes_only_after_server_confirmation() {
    let root = temp_dir("song_delete");
    let device_file = root.join("device.json");
    let server = MockServer::start(vec![
        (200, r#"{"success":true}"#.into()),
        (403, r#"{"success":false,"error":"Device revoked"}"#.into()),
    ]);
    let expires = (Utc::now() + Duration::days(1)).to_rfc3339();
    save_device_auth(
        &device_file,
        &DeviceAuthState {
            base_url: server.base_url.clone(),
            access_token: "test-access".into(),
            access_token_expires_at: expires.clone(),
            refresh_token: "test-refresh".into(),
            refresh_token_expires_at: expires,
            ..Default::default()
        },
    );
    let mut client = SongApiClient::new(&server.base_url, &device_file);
    assert!(client.delete_song("0123456789abcdef01234567").is_ok());
    assert_eq!(
        client.delete_song("0123456789abcdef01234567"),
        Err(ApiError::Unauthorized)
    );
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].starts_with("POST /api/songs/desktop-delete "));
    assert!(requests[0]
        .to_lowercase()
        .contains("authorization: bearer test-access"));
    drop(requests);
    drop(server);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn client_pairs_refreshes_and_creates_with_bearer_token() {
    let root = temp_dir("sync_pair");
    let device_file = root.join("device.json");
    let future = (Utc::now() + Duration::days(30)).to_rfc3339();
    let soon = (Utc::now() + Duration::minutes(1)).to_rfc3339();
    let server = MockServer::start(vec![
        (
            200,
            format!(
                r#"{{"success":true,"deviceId":"dev-1","accessToken":"old","accessTokenExpiresAt":"{soon}","refreshToken":"refresh-1","refreshTokenExpiresAt":"{future}"}}"#
            ),
        ),
        (
            200,
            format!(
                r#"{{"success":true,"deviceId":"dev-1","accessToken":"new-token","accessTokenExpiresAt":"{future}","refreshToken":"refresh-2","refreshTokenExpiresAt":"{future}"}}"#
            ),
        ),
        (
            200,
            r#"{"success":true,"newSong":{"_id":"song-1","title":"Created","lyrics":"words","source":"desktop"}}"#
                .into(),
        ),
    ]);

    let mut client = SongApiClient::new(&server.base_url, &device_file);
    assert!(!client.is_paired());
    client.pair("code-123", "Test PC").unwrap();
    assert!(client.is_paired());
    assert_eq!(client.paired_device_name(), "Test PC");

    let stored = load_device_auth(&device_file, &server.base_url);
    assert_eq!(stored.refresh_token, "refresh-1");
    assert!(stored.is_paired());

    let mut api = to_api_song(&Song::new("Created", "words"), Some("operator"));
    api.edited_by = Some("operator".into());
    let created = client.create_song(&api).unwrap();
    assert_eq!(created.id, "song-1");

    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 3);
    assert!(requests[0].starts_with("POST /api/auth/pair "));
    assert!(requests[1].starts_with("POST /api/auth/refresh "));
    assert!(requests[2].starts_with("POST /api/songs "));
    assert!(requests[2]
        .to_lowercase()
        .contains("authorization: bearer new-token"));
    assert!(requests[2].contains("\"editedBy\": \"operator\""));
    let stored = load_device_auth(&device_file, &server.base_url);
    assert_eq!(stored.refresh_token, "refresh-2");

    // Device tokens are bound to the server URL.
    let other = load_device_auth(&device_file, "https://other.example");
    assert!(!other.is_paired());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn client_update_reports_conflict_and_duplicate() {
    let root = temp_dir("sync_conflict");
    let device_file = root.join("device.json");
    let server = MockServer::start(vec![
        (
            409,
            r#"{"success":false,"error":"Edited on web","serverSong":{"_id":"song-1","title":"Web title","lyrics":"web words","source":"web","owner":"web"}}"#
                .into(),
        ),
        (
            409,
            r#"{"success":false,"error":"Duplicate","duplicateOf":{"id":"song-2","title":"Other title"}}"#
                .into(),
        ),
    ]);
    let mut client = SongApiClient::new(&server.base_url, &device_file);
    let api = to_api_song(&Song::new("Local title", "local words"), None);
    let conflict = client.update_song("song-1", &api).unwrap_err();
    match conflict {
        ApiError::Conflict { error, server_song } => {
            assert_eq!(error, "Edited on web");
            assert_eq!(server_song.unwrap().title, "Web title");
        }
        other => panic!("expected conflict, got {other:?}"),
    }
    let duplicate = client.update_song("song-1", &api).unwrap_err();
    match duplicate {
        ApiError::Duplicate { existing_id, title } => {
            assert_eq!(existing_id, "song-2");
            assert_eq!(title, "Other title");
        }
        other => panic!("expected duplicate, got {other:?}"),
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn import_real_videopsalm_db_when_configured() {
    let Ok(path) = std::env::var("MPH_REAL_DB") else {
        return;
    };
    let root = temp_dir("real_db");
    let store = test_store(&root);
    let bible = store
        .import_sqlite_bible(std::path::Path::new(&path))
        .unwrap();
    eprintln!(
        "imported real SQLite Bible: {} with {} verses",
        bible.name,
        bible.verses.len()
    );
    assert!(bible.verses.len() > 30_000);
    assert!(!bible.verses[0].book.is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn bundle_round_trip_real_data_when_configured() {
    let Ok(local_dir) = std::env::var("MPH_REAL_LIBRARY_DIR") else {
        return;
    };
    let real_store = LocalDataStore::new(StorePaths {
        local_data_dir: PathBuf::from(&local_dir),
        app_data_dir: PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
            .join("MPH_projector"),
        assets_base_dir: PathBuf::from("."),
    });
    let data = real_store.load();
    assert!(!data.songs.is_empty());
    let root = temp_dir("real_bundle");
    let bundle = root.join("real.mphbundle");
    export_bundle(&data, &bundle).unwrap();
    let target = test_store(&root.join("target"));
    let imported = import_bundle(&bundle, &target).unwrap();
    eprintln!(
        "real bundle: {} songs, {} agenda, {} bibles, {} backgrounds",
        imported.songs.len(),
        imported.agenda.len(),
        imported.bibles.len(),
        imported.backgrounds.len()
    );
    assert_eq!(imported.songs.len(), data.songs.len());
    assert_eq!(imported.agenda.len(), data.agenda.len());
    assert_eq!(imported.bibles.len(), data.bibles.len());
    assert_eq!(imported.backgrounds.len(), data.backgrounds.len());
    for asset in &imported.backgrounds {
        assert!(PathBuf::from(&asset.file_path).is_file());
    }
    let _ = fs::remove_dir_all(root);
}
