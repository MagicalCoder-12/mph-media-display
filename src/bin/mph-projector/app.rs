//! MPH Songs desktop shell: a Word-style ribbon over the existing library.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout,
    Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder,
};
use mph_core::*;

use crate::icons::Icon;
use crate::ribbon_ui::{self, group_caption, group_separator};
use crate::theme;
use crate::video::{VideoPlayer, VIDEO_HEIGHT, VIDEO_WIDTH};

const GROUP_PAD_X: f32 = 8.0;

const FONT_FAMILIES: &[&str] = &[
    "Segoe UI",
    "Arial",
    "Calibri",
    "Cambria",
    "Georgia",
    "Verdana",
    "Trebuchet MS",
    "Times New Roman",
    "Tahoma",
    "Century Gothic",
    "Nirmala UI",
    "Noto Sans Telugu",
    "Noto Serif Telugu",
    "Ramabhadra",
    "Baloo Tammudu 2",
];

const FONT_SIZES: &[i32] = &[
    8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112,
    128, 144, 160, 176, 192, 200,
];

const TEXT_COLOR_PRESETS: [Color32; 5] = [
    Color32::WHITE,
    Color32::from_rgb(255, 222, 0),
    Color32::BLACK,
    Color32::from_rgb(134, 169, 214),
    Color32::from_rgb(119, 163, 66),
];

const BG_PRESETS: [Color32; 6] = [
    Color32::from_rgb(22, 34, 52),
    Color32::from_rgb(12, 79, 105),
    Color32::from_rgb(74, 33, 95),
    Color32::from_rgb(104, 55, 36),
    Color32::from_rgb(49, 80, 58),
    Color32::from_rgb(238, 240, 243),
];

const LINE_SPACINGS: &[(&str, f32)] = &[
    ("1.0", 1.0),
    ("1.15", 1.15),
    ("1.3", 1.3),
    ("1.5", 1.5),
    ("2.0", 2.0),
    ("3.0", 3.0),
];

const ASPECT_RATIOS: &[&str] = &["Current", "4:3.2", "4:3", "16:10", "16:9", "9:16", "16:8"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Workspace {
    Songs,
    Bible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortMode {
    Alphabetical,
    Recent,
    Oldest,
}

impl SortMode {
    fn label(self) -> &'static str {
        match self {
            SortMode::Alphabetical => "Alphabetical",
            SortMode::Recent => "Recent",
            SortMode::Oldest => "Oldest",
        }
    }
}

#[derive(Debug, Clone)]
struct UiFormat {
    font_family: String,
    font_size: f32,
    bold: bool,
    italic: bool,
    underline: bool,
    shadow: bool,
    text_color: Color32,
    alignment: String,
    line_spacing: f32,
}

impl Default for UiFormat {
    fn default() -> Self {
        Self {
            font_family: "Segoe UI".into(),
            font_size: 56.0,
            bold: true,
            italic: false,
            underline: false,
            shadow: true,
            text_color: Color32::WHITE,
            alignment: "Centre".into(),
            line_spacing: 1.0,
        }
    }
}

struct LoadResult {
    data: Result<AppData, String>,
    discovered_backgrounds: Vec<BackgroundAsset>,
    elapsed_ms: u64,
}

struct SyncDone {
    original: Vec<Song>,
    songs: Vec<Song>,
    queue_results: Vec<(Song, Result<ApiSong, ApiError>)>,
    result: Result<SyncSummary, ApiError>,
}

struct SaveSyncMessage {
    song_id: String,
    sent_song: Song,
    result: Result<ApiSong, ApiError>,
    background_retry: bool,
}

struct Toast {
    title: String,
    message: String,
    error: bool,
    expires: Instant,
}

struct PairDialog {
    code: String,
    device_name: String,
    error: Option<String>,
    busy: bool,
    paired_name: Option<String>,
}

struct ConflictDialog {
    song_id: String,
    api: ApiSong,
    server_song: Option<ApiSong>,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy)]
enum MediaDragKind {
    Move,
    Resize,
}

#[derive(Debug, Clone, Copy)]
struct MediaDragState {
    kind: MediaDragKind,
    start_pointer: egui::Pos2,
    start_scale: f32,
    start_offset_x: f32,
    start_offset_y: f32,
    /// Image rectangle at the moment the drag began (for corner-anchored resize).
    start_rect: egui::Rect,
}

/// Snapshot of everything shown on the projector while Freeze is enabled.
#[derive(Clone)]
struct FrozenFrame {
    slide_text: String,
    format: UiFormat,
    prefs: BackgroundPreferences,
    stage: StageMode,
    background_texture: Option<TextureHandle>,
    header_logo: Option<TextureHandle>,
    media_transform: (f32, f32, f32),
    /// Keep streaming video frames on the projector while frozen.
    live_video: bool,
    started: Instant,
}

pub struct StartupOptions {
    pub data_dir: Option<PathBuf>,
    pub screenshot_path: Option<PathBuf>,
    pub start_tab: Option<String>,
    pub start_workspace: Option<String>,
    pub open_projector: bool,
}

pub struct ProjectorApp {
    store: LocalDataStore,
    data: AppData,
    loading_rx: Option<mpsc::Receiver<LoadResult>>,
    load_elapsed_ms: u64,

    active_tab: RibbonTab,
    workspace: Workspace,
    format: UiFormat,
    max_lines: usize,

    song_deck: SlideDeck,
    selected_slide: usize,
    selected_song: Option<usize>,
    editing: Song,
    dirty: bool,
    search: String,
    sort_mode: SortMode,
    filtered: Vec<usize>,
    title_cache: Vec<String>,

    stage_mode: StageMode,
    projector_on: bool,
    frozen: Option<FrozenFrame>,
    ribbon_collapsed: bool,
    transition_started: Instant,
    thumbnails: crate::thumbnails::Thumbnails,
    header_logo: Option<TextureHandle>,
    background_texture: Option<TextureHandle>,
    loaded_background_id: Option<String>,
    image_search: String,
    video_search: String,
    media_drag: Option<MediaDragState>,

    bible_index: usize,
    bible_reference: String,
    bible_matches: Vec<BibleVerse>,
    bible_message: String,
    bible_deck: SlideDeck,
    bible_books: Vec<String>,
    bible_book: Option<String>,
    bible_chapters: Vec<i32>,
    bible_verse_numbers: Vec<i32>,
    bible_chapter: Option<i32>,
    bible_book_offset: Option<f32>,
    /// Multi-verse selection (indices into `bible_matches`) for the agenda.
    verse_selection: Option<Range<usize>>,
    verse_select_anchor: Option<usize>,
    verse_dragging: bool,

    selected_range: Option<Range<usize>>,
    pending_cursor: Option<usize>,
    app_clipboard: String,

    agenda_selected: Option<usize>,
    sync_rx: Option<mpsc::Receiver<SyncDone>>,
    save_sync_rx: Option<mpsc::Receiver<SaveSyncMessage>>,
    delete_rx: Option<mpsc::Receiver<(Song, Result<(), ApiError>)>>,
    pair_rx: Option<mpsc::Receiver<Result<(), String>>>,
    syncing: bool,
    sync_status: String,
    pair_dialog: Option<PairDialog>,
    conflict_dialog: Option<ConflictDialog>,
    outbox: Vec<mph_core::sync_activity::PendingSong>,
    outbox_ready: bool,
    sync_history: Vec<mph_core::sync_activity::HistoryEntry>,
    history_open: bool,
    last_queue_retry: Instant,
    queue_retry_paused: bool,
    aspect_ratio_dialog_open: bool,
    aspect_ratio_input: String,

    update_rx: Option<mpsc::Receiver<Result<Option<mph_core::update::UpdateInfo>, String>>>,
    download_rx: Option<mpsc::Receiver<Result<PathBuf, String>>>,
    available_update: Option<mph_core::update::UpdateInfo>,
    downloaded_update: Option<PathBuf>,
    update_dialog_open: bool,
    update_manual: bool,
    update_status: String,

    video_player: Option<VideoPlayer>,
    video_path: Option<String>,
    video_error: Option<String>,

    notice: Option<(String, String)>,
    toasts: Vec<Toast>,
    status_message: String,
    last_save_ms: Option<u64>,

    screenshot_path: Option<PathBuf>,
    screenshot_frames: u32,
    screenshot_requested: bool,
    screenshot_state: Arc<Mutex<Option<Result<(), String>>>>,
}

impl ProjectorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, options: StartupOptions) -> Self {
        crate::fonts::install(&cc.egui_ctx);
        theme::install(&cc.egui_ctx);
        let header_logo = image::load_from_memory(include_bytes!("../../../assets/f3-logo.jpg"))
            .ok()
            .map(|image| {
                let rgba = image.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                cc.egui_ctx
                    .load_texture("header-logo", image, egui::TextureOptions::LINEAR)
            });

        let mut paths = StorePaths::from_env();
        if let Some(dir) = options.data_dir {
            paths.local_data_dir = dir;
        }
        let store = LocalDataStore::new(paths);
        let load_paths = store.paths.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let started = Instant::now();
            let loader = LocalDataStore::new(load_paths);
            let data = loader
                .load_checked()
                .map(|mut data| {
                    let aliases = mph_core::store::deduplicate_backgrounds(&mut data.backgrounds);
                    if let Some(id) = data.background_preferences.selected_background_id.as_ref() {
                        if let Some(original) = aliases.get(id) {
                            data.background_preferences.selected_background_id =
                                Some(original.clone());
                        }
                    }
                    data
                })
                .map_err(|e| e.to_string());
            let mut discovered_backgrounds = loader.discover_background_assets();
            mph_core::store::deduplicate_backgrounds(&mut discovered_backgrounds);
            let _ = tx.send(LoadResult {
                data,
                discovered_backgrounds,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        });

        let start_tab = match options.start_tab.as_deref().unwrap_or("") {
            "background" => RibbonTab::Background,
            "help" => RibbonTab::Help,
            _ => RibbonTab::Text,
        };
        let start_workspace = if options.start_workspace.as_deref() == Some("bible") {
            Workspace::Bible
        } else {
            Workspace::Songs
        };

        Self {
            store,
            data: AppData::default(),
            loading_rx: Some(rx),
            load_elapsed_ms: 0,
            active_tab: start_tab,
            workspace: start_workspace,
            format: UiFormat::default(),
            max_lines: 4,
            song_deck: SlideDeck::default(),
            selected_slide: 0,
            selected_song: None,
            editing: Song::default(),
            dirty: false,
            search: String::new(),
            sort_mode: SortMode::Alphabetical,
            filtered: Vec::new(),
            title_cache: Vec::new(),
            stage_mode: StageMode::Slide,
            projector_on: options.open_projector,
            frozen: None,
            ribbon_collapsed: false,
            transition_started: Instant::now(),
            thumbnails: Default::default(),
            header_logo,
            background_texture: None,
            loaded_background_id: None,
            image_search: String::new(),
            video_search: String::new(),
            media_drag: None,
            bible_index: 0,
            bible_reference: "John 3:16".into(),
            bible_matches: Vec::new(),
            bible_message: "Type a reference such as John 3:16 or Psalm 23:1-6.".into(),
            bible_deck: SlideDeck::default(),
            bible_books: Vec::new(),
            bible_book: None,
            bible_chapters: Vec::new(),
            bible_verse_numbers: Vec::new(),
            bible_chapter: None,
            bible_book_offset: None,
            verse_selection: None,
            verse_select_anchor: None,
            verse_dragging: false,
            selected_range: None,
            pending_cursor: None,
            app_clipboard: String::new(),
            agenda_selected: None,
            sync_rx: None,
            save_sync_rx: None,
            delete_rx: None,
            pair_rx: None,
            syncing: false,
            sync_status: "Unpaired".into(),
            pair_dialog: None,
            conflict_dialog: None,
            outbox: Vec::new(),
            outbox_ready: false,
            sync_history: Vec::new(),
            history_open: false,
            last_queue_retry: Instant::now(),
            queue_retry_paused: false,
            aspect_ratio_dialog_open: false,
            aspect_ratio_input: String::new(),
            update_rx: None,
            download_rx: None,
            available_update: None,
            downloaded_update: None,
            update_dialog_open: false,
            update_manual: false,
            update_status: "Updates have not been checked.".into(),
            video_player: None,
            video_path: None,
            video_error: None,
            notice: None,
            toasts: Vec::new(),
            status_message: "Loading library...".into(),
            last_save_ms: None,
            screenshot_path: options.screenshot_path,
            screenshot_frames: 0,
            screenshot_requested: false,
            screenshot_state: Arc::new(Mutex::new(None)),
        }
    }

    fn poll_load(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.loading_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.loading_rx = None;
                self.finish_load(result, ctx);
                ctx.request_repaint();
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(25));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.loading_rx = None;
                self.finish_load(
                    LoadResult {
                        data: Err("Library loading stopped unexpectedly.".into()),
                        discovered_backgrounds: Vec::new(),
                        elapsed_ms: 0,
                    },
                    ctx,
                );
            }
        }
    }

    fn finish_load(&mut self, result: LoadResult, ctx: &egui::Context) {
        let mut data = match result.data {
            Ok(data) => data,
            Err(error) => {
                self.notice = Some(("Library could not be loaded".into(), format!("{error}. Existing files are preserved. Restore a valid backup before saving.")));
                self.status_message = "Library unavailable".into();
                return;
            }
        };
        if data.backgrounds.is_empty() {
            data.backgrounds = result.discovered_backgrounds;
        }
        self.data = data;
        match mph_core::sync_activity::load_queue(&self.store.paths.local_data_dir) {
            Ok(queue) => {
                self.outbox = queue;
                self.outbox_ready = true;
            }
            Err(error) => self.notice = Some(("Offline queue unavailable".into(), error)),
        }
        match mph_core::sync_activity::load_history(&self.store.paths.local_data_dir) {
            Ok(history) => self.sync_history = history,
            Err(error) => self.notice = Some(("Sync history unavailable".into(), error)),
        }
        self.load_elapsed_ms = result.elapsed_ms;
        self.rebuild_title_cache();
        self.apply_filter();
        if let Some(&index) = self.filtered.first() {
            self.selected_song = Some(index);
            self.editing = self.data.songs[index].clone();
            self.dirty = false;
        } else {
            self.selected_song = None;
            self.editing = Song::default();
            self.dirty = false;
        }
        self.max_lines = 4;
        self.selected_slide = 0;
        self.rebuild_deck();
        if self.workspace == Workspace::Bible {
            self.go_to_bible_reference();
        }
        self.load_background_texture(ctx);
        self.refresh_sync_status();
        self.status_message = format!(
            "Loaded {} songs in {} ms",
            self.data.songs.len(),
            self.load_elapsed_ms
        );
        if self.data.sync.auto_check_updates && self.screenshot_path.is_none() {
            self.start_update_check(false);
        }
    }

    fn rebuild_title_cache(&mut self) {
        self.title_cache = self
            .data
            .songs
            .iter()
            .map(|song| song.title.to_lowercase())
            .collect();
    }

    fn apply_filter(&mut self) {
        let query = self.search.trim().to_lowercase();
        let long_enough = query.chars().count() >= 2;
        let mut list: Vec<usize> = (0..self.data.songs.len())
            .filter(|&index| {
                if query.is_empty() {
                    return true;
                }
                if self
                    .title_cache
                    .get(index)
                    .is_some_and(|title| title.contains(&query))
                {
                    return true;
                }
                long_enough
                    && self.data.songs[index]
                        .lyrics
                        .to_lowercase()
                        .contains(&query)
            })
            .collect();
        match self.sort_mode {
            SortMode::Alphabetical => list.sort_by(|&a, &b| {
                self.title_cache[a]
                    .cmp(&self.title_cache[b])
                    .then_with(|| a.cmp(&b))
            }),
            SortMode::Recent => list.sort_by(|&a, &b| {
                self.data.songs[b]
                    .updated_at
                    .cmp(&self.data.songs[a].updated_at)
            }),
            SortMode::Oldest => list.sort_by(|&a, &b| {
                self.data.songs[a]
                    .updated_at
                    .cmp(&self.data.songs[b].updated_at)
            }),
        }
        self.filtered = list;
    }

    fn commit_editing(&mut self) {
        if !self.dirty {
            return;
        }
        if let Some(index) = self.selected_song {
            if index < self.data.songs.len() {
                let title = self.editing.title.to_lowercase();
                self.data.songs[index] = self.editing.clone();
                if let Some(cache) = self.title_cache.get_mut(index) {
                    *cache = title;
                }
            }
        }
    }

    fn select_song(&mut self, index: usize) {
        if index >= self.data.songs.len() || self.selected_song == Some(index) {
            return;
        }
        self.commit_editing();
        self.selected_song = Some(index);
        self.editing = self.data.songs[index].clone();
        self.selected_slide = 0;
        self.selected_range = None;
        self.rebuild_deck();
        self.stage_mode = StageMode::Slide;
        self.transition_started = Instant::now();
        self.status_message = format!("Opened {}", display_title(&self.editing.title));
    }

    fn new_song(&mut self) {
        if self.cloud_operation_busy() {
            return;
        }
        self.commit_editing();
        let song = Song::new("", "");
        self.data.songs.push(song.clone());
        let index = self.data.songs.len() - 1;
        self.title_cache.push(String::new());
        self.selected_song = Some(index);
        self.editing = song;
        self.search.clear();
        self.apply_filter();
        self.selected_slide = 0;
        self.selected_range = None;
        self.rebuild_deck();
        self.dirty = true;
        self.status_message = "New song".into();
    }

    fn delete_current_song(&mut self) {
        if self.cloud_operation_busy() {
            return;
        }
        let Some(index) = self.selected_song.filter(|&i| i < self.data.songs.len()) else {
            return;
        };
        self.commit_editing();
        let song = self.data.songs[index].clone();
        let remote = song.source_id.is_some();
        let config = self.store.load_sync_config();
        let device_file = self.store.paths.device_file();
        if remote && !load_device_auth(&device_file, &config.base_url).is_paired() {
            self.notice = Some((
                "Pair required".into(),
                "Pair this projector with the website before deleting a linked song.".into(),
            ));
            return;
        }
        let description = if remote {
            format!(
                "Delete \"{}\" from this library and the website? This cannot be undone.",
                display_title(&song.title)
            )
        } else {
            format!(
                "Delete \"{}\" from this local library? This cannot be undone.",
                display_title(&song.title)
            )
        };
        if rfd::MessageDialog::new()
            .set_title("Delete song")
            .set_description(description)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            != rfd::MessageDialogResult::Yes
        {
            return;
        }
        if let Some(id) = song.source_id.clone() {
            let (tx, rx) = mpsc::channel();
            self.delete_rx = Some(rx);
            self.status_message = "Deleting song from website...".into();
            self.toast(
                "Deleting song",
                "Waiting for the website to confirm deletion.",
                false,
            );
            thread::spawn(move || {
                let mut client = SongApiClient::new(&config.base_url, &device_file);
                let result = client.delete_song(&id);
                let _ = tx.send((song, result));
            });
        } else {
            self.finish_song_deletion(song);
        }
    }

    fn finish_song_deletion(&mut self, song: Song) {
        let Some(index) = self.data.songs.iter().position(|s| s.id == song.id) else {
            return;
        };
        // Keep edits made while the remote request was in flight as a local copy.
        let edited = if self.editing.id == song.id && self.editing != song {
            Some(self.editing.clone())
        } else if self.data.songs[index] != song {
            Some(self.data.songs[index].clone())
        } else {
            None
        };
        if let Some(mut copy) = edited {
            copy.source_id = None;
            self.data.songs[index] = copy.clone();
            if self.editing.id == song.id {
                self.editing = copy;
            }
            self.status_message = "Website song deleted; newer edits kept locally.".into();
        } else {
            self.data.songs.remove(index);
            for item in &mut self.data.agenda {
                if item.song_id.as_deref() == Some(song.id.as_str()) {
                    item.song_id = None;
                }
            }
            if self.selected_song == Some(index) {
                self.selected_song = None;
                self.editing = Song::default();
                self.dirty = false;
                self.selected_slide = 0;
            } else if let Some(selected) = self.selected_song.as_mut() {
                if *selected > index {
                    *selected -= 1;
                }
            }
            self.status_message = "Song deleted".into();
        }
        self.rebuild_title_cache();
        self.apply_filter();
        self.rebuild_deck();
        if let Err(error) = self
            .store
            .save(&self.data)
            .and_then(|_| self.store.save_agenda(&self.data.agenda))
        {
            self.notice = Some(("Local save failed".into(), error.to_string()));
        } else if !self.data.songs.iter().any(|s| s.id == song.id) {
            let mut queue = self.outbox.clone();
            queue.retain(|p| p.song.id != song.id);
            self.persist_outbox(queue);
        }
    }

    fn save_library(&mut self) {
        if self.cloud_operation_busy() {
            return;
        }
        self.commit_editing();
        if self.editing.title.trim().is_empty() {
            self.notice = Some((
                "Title needed".into(),
                "Enter a song title before saving.".into(),
            ));
            return;
        }
        let current = self
            .selected_song
            .filter(|&index| index < self.data.songs.len());
        let duplicate = self
            .data
            .songs
            .iter()
            .enumerate()
            .find(|(index, song)| {
                Some(*index) != current
                    && is_same_song(
                        &self.editing.title,
                        &self.editing.lyrics,
                        &song.title,
                        &song.lyrics,
                    )
            })
            .map(|(_, song)| song.title.clone());
        if let Some(existing) = duplicate {
            self.notice = Some((
                "Duplicate song".into(),
                format!(
                    "\"{}\" matches \"{}\". Change the title or lyrics before saving.",
                    display_title(&self.editing.title),
                    display_title(&existing)
                ),
            ));
            return;
        }

        let original_updated_at = current
            .and_then(|index| self.data.songs.get(index))
            .map(|song| song.updated_at.clone())
            .unwrap_or_default();
        let timestamp = now_iso();
        if self.editing.created_at.is_empty() {
            self.editing.created_at = timestamp.clone();
        }
        self.editing.updated_at = timestamp;
        if let Some(index) = current {
            self.data.songs[index] = self.editing.clone();
            if let Some(cache) = self.title_cache.get_mut(index) {
                *cache = self.editing.title.to_lowercase();
            }
        } else {
            let index = self.data.songs.len();
            self.data.songs.push(self.editing.clone());
            self.title_cache.push(self.editing.title.to_lowercase());
            self.selected_song = Some(index);
        }

        let started = Instant::now();
        match self.store.save(&self.data) {
            Ok(()) => {
                self.dirty = false;
                let elapsed = started.elapsed().as_millis() as u64;
                self.last_save_ms = Some(elapsed);
                self.status_message =
                    format!("Saved {} songs in {} ms", self.data.songs.len(), elapsed);
                self.apply_filter();
                let saved_song = self.editing.clone();
                let original = original_updated_at;
                self.push_saved_song(saved_song, original);
            }
            Err(error) => {
                self.notice = Some(("Save failed".into(), error.to_string()));
            }
        }
    }

    // ------------------------------------------------------------------
    // Cloud sync, pairing, and conflict resolution
    // ------------------------------------------------------------------

    fn start_update_check(&mut self, manual: bool) {
        if manual {
            self.update_dialog_open = true;
        }
        if self.update_rx.is_some() || self.download_rx.is_some() {
            return;
        }
        self.update_manual = manual;
        self.update_status = "Checking GitHub releases…".into();
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(mph_core::update::check());
        });
    }

    fn poll_updates(&mut self, ctx: &egui::Context) {
        match self.update_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(result)) => {
                self.update_rx = None;
                match result {
                    Ok(Some(info)) => {
                        self.update_status = format!("Version {} is available.", info.version);
                        self.available_update = Some(info);
                        self.downloaded_update = None;
                        self.toast(
                            "Update available",
                            "Open Help → Updates to review and install it.",
                            false,
                        );
                    }
                    Ok(None) => {
                        self.available_update = None;
                        self.downloaded_update = None;
                        self.update_status = "You have the latest release.".into();
                        if self.update_manual {
                            self.toast("Up to date", &self.update_status.clone(), false);
                        }
                    }
                    Err(error) => {
                        self.update_status = error.clone();
                        if self.update_manual {
                            self.toast("Update check failed", &error, true);
                        }
                    }
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.update_rx = None;
                self.update_status = "Update check stopped unexpectedly.".into();
            }
            _ => {}
        }
        match self.download_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(result)) => {
                self.download_rx = None;
                match result {
                    Ok(path) => {
                        self.downloaded_update = Some(path);
                        self.update_status =
                            "Installer downloaded and verified. Ready to install.".into();
                        self.toast(
                            "Update ready",
                            "Open Updates to install the verified MSI.",
                            false,
                        );
                    }
                    Err(error) => {
                        self.update_status = error.clone();
                        self.toast("Download failed", &error, true);
                    }
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.download_rx = None;
                self.update_status = "Update download stopped unexpectedly.".into();
            }
            _ => {}
        }
        if self.update_rx.is_some() || self.download_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn start_update_download(&mut self) {
        let Some(info) = self.available_update.clone() else {
            return;
        };
        if self.download_rx.is_some() || self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.download_rx = Some(rx);
        self.update_status = "Downloading and verifying the installer…".into();
        thread::spawn(move || {
            let _ = tx.send(mph_core::update::download(&info));
        });
    }

    fn install_update(&mut self, ctx: &egui::Context) {
        if self.dirty
            || self.projector_on
            || self.syncing
            || self.save_sync_rx.is_some()
            || self.delete_rx.is_some()
        {
            self.toast(
                "Cannot install yet",
                "Save your changes, close the projector, and wait for cloud operations to finish.",
                false,
            );
            return;
        }
        let (Some(path), Some(info)) = (&self.downloaded_update, &self.available_update) else {
            return;
        };
        match mph_core::update::launch_installer(path, info) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(error) => self.toast("Installer failed", &error, true),
        }
    }

    fn show_updates(&mut self, ctx: &egui::Context) {
        if !self.update_dialog_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Updates")
            .open(&mut open).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(format!("Installed version {}", env!("CARGO_PKG_VERSION")));
                ui.label(&self.update_status);
                ui.add_space(8.0);
                if let Some(info) = &self.available_update {
                    ui.label(format!("Available version {}", info.version));
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.update_rx.is_none() && self.download_rx.is_none(), egui::Button::new("Check again")).clicked() {
                        self.start_update_check(true);
                    }
                    if self.available_update.is_some() && self.downloaded_update.is_none()
                        && ui.add_enabled(self.download_rx.is_none(), egui::Button::new("Download MSI")).clicked() {
                        self.start_update_download();
                    }
                    if self.downloaded_update.is_some() && ui.button("Install and close").clicked() {
                        self.install_update(ctx);
                    }
                });
                ui.label(RichText::new("Windows Installer will ask for permission. Reopen the app after installation.").size(11.0).color(theme::TEXT_SECONDARY));
            });
        self.update_dialog_open = open;
    }

    fn toast(&mut self, title: &str, message: &str, error: bool) {
        if let Some(existing) = self
            .toasts
            .iter_mut()
            .find(|t| t.title == title && t.message == message)
        {
            existing.expires = Instant::now() + Duration::from_secs(if error { 10 } else { 5 });
            return;
        }
        if self.toasts.len() >= 4 {
            self.toasts.remove(0);
        }
        self.toasts.push(Toast {
            title: title.into(),
            message: message.into(),
            error,
            expires: Instant::now() + Duration::from_secs(if error { 10 } else { 5 }),
        });
    }

    fn cloud_operation_busy(&mut self) -> bool {
        if self.syncing || self.save_sync_rx.is_some() || self.delete_rx.is_some() {
            self.status_message = "A cloud operation is in progress.".into();
            self.toast(
                "Operation in progress",
                "Wait for the current sync or deletion to finish, then try again.",
                false,
            );
            true
        } else {
            false
        }
    }

    fn refresh_sync_status(&mut self) {
        let config = self.store.load_sync_config();
        let device = load_device_auth(&self.store.paths.device_file(), &config.base_url);
        self.sync_status = if device.is_paired() {
            if device.device_name.trim().is_empty() {
                "Paired".to_string()
            } else {
                format!("Paired as {}", device.device_name)
            }
        } else {
            "Unpaired".to_string()
        };
    }

    fn persist_outbox(&mut self, queue: Vec<mph_core::sync_activity::PendingSong>) -> bool {
        if !self.outbox_ready {
            self.notice = Some((
                "Offline queue unavailable".into(),
                "Restore the queue file before syncing.".into(),
            ));
            return false;
        }
        match mph_core::sync_activity::save_queue(&self.store.paths.local_data_dir, &queue) {
            Ok(()) => {
                self.outbox = queue;
                true
            }
            Err(error) => {
                self.notice = Some(("Queue save failed".into(), error));
                false
            }
        }
    }

    fn acknowledge_song(&mut self, sent: &Song, remote: &ApiSong) {
        let song_id = sent.id.as_str();
        if remote.id.is_empty() {
            return;
        }
        if let Some(song) = self.data.songs.iter_mut().find(|s| s.id == song_id) {
            song.source_id = Some(remote.id.clone());
            if !remote.updated_at.is_empty() {
                song.updated_at = remote.updated_at.clone();
            }
            if self.editing.id == song_id && !self.dirty {
                self.editing = song.clone();
            }
        }
        if let Err(error) = self.store.save(&self.data) {
            self.notice = Some(("Local save failed".into(), error.to_string()));
            return;
        }
        let mut queue = self.outbox.clone();
        queue.retain(|p| p.song.id != song_id || p.song != *sent);
        if let Some(pending) = queue.iter_mut().find(|p| p.song.id == song_id) {
            pending.song.source_id = Some(remote.id.clone());
            pending.expected_updated_at = Some(remote.updated_at.clone());
        }
        self.persist_outbox(queue);
    }

    fn record_sync_activity(&mut self, operation: &str, success: bool, detail: &str) {
        let entry = mph_core::sync_activity::HistoryEntry {
            at: now_iso(),
            operation: operation.into(),
            success,
            detail: detail.into(),
        };
        match mph_core::sync_activity::record_history(&self.store.paths.local_data_dir, entry) {
            Ok(()) => {
                if let Ok(history) =
                    mph_core::sync_activity::load_history(&self.store.paths.local_data_dir)
                {
                    self.sync_history = history;
                }
            }
            Err(error) => self.notice = Some(("Sync history could not be saved".into(), error)),
        }
    }

    fn push_saved_song(&mut self, song: Song, original_updated_at: String) {
        if self.screenshot_path.is_some() {
            return;
        }
        let mut queue = self.outbox.clone();
        mph_core::sync_activity::enqueue(&mut queue, song.clone(), original_updated_at);
        if !self.persist_outbox(queue) {
            return;
        }
        self.queue_retry_paused = false;
        if self.syncing || self.save_sync_rx.is_some() || self.delete_rx.is_some() {
            return;
        }
        let config = self.store.load_sync_config();
        let device_file = self.store.paths.device_file();
        let device = load_device_auth(&device_file, &config.base_url);
        if !device.is_paired() {
            self.status_message = "Saved locally · queued until paired".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let song_id = song.id.clone();
        let pending = self
            .outbox
            .iter()
            .find(|p| p.song.id == song_id)
            .unwrap()
            .clone();
        let sent_song = pending.song.clone();
        let base_url = config.base_url.clone();
        thread::spawn(move || {
            let mut client = SongApiClient::new(&base_url, &device_file);
            let result = mph_core::sync_activity::send_pending(&mut client, &pending);
            let _ = tx.send(SaveSyncMessage {
                song_id,
                sent_song,
                result,
                background_retry: false,
            });
        });
        self.save_sync_rx = Some(rx);
        self.status_message = format!("Saved {} · syncing", display_title(&self.editing.title));
    }

    fn start_sync(&mut self) {
        if self.cloud_operation_busy() || self.screenshot_path.is_some() {
            return;
        }
        if !self.outbox_ready {
            self.notice = Some((
                "Sync blocked".into(),
                "Restore the offline queue before syncing.".into(),
            ));
            return;
        }
        self.queue_retry_paused = false;
        let config = self.store.load_sync_config();
        let device_file = self.store.paths.device_file();
        if !load_device_auth(&device_file, &config.base_url).is_paired() {
            self.status_message = "Pair this device to sync.".into();
            self.toast(
                "Pairing required",
                "Please pair this device to sync.",
                false,
            );
            return;
        }
        let base_url = config.base_url.clone();
        self.commit_editing();
        let songs = self.data.songs.clone();
        let queued = self.outbox.clone();
        let (tx, rx) = mpsc::channel();
        self.sync_rx = Some(rx);
        self.syncing = true;
        self.status_message = "Syncing with the cloud...".into();
        self.toast(
            "Sync started",
            "Your song library is syncing with the website.",
            false,
        );
        thread::spawn(move || {
            let mut client = SongApiClient::new(&base_url, &device_file);
            let mut temp = AppData {
                songs: songs.clone(),
                ..Default::default()
            };
            let mut queue_results = Vec::new();
            let mut failure = None;
            for pending in queued {
                let result = mph_core::sync_activity::send_pending(&mut client, &pending);
                if let Ok(remote) = &result {
                    if let Some(song) = temp.songs.iter_mut().find(|s| s.id == pending.song.id) {
                        song.source_id = Some(remote.id.clone());
                        if !remote.updated_at.is_empty() {
                            song.updated_at = remote.updated_at.clone();
                        }
                    }
                } else if let Err(error) = &result {
                    failure = Some(error.clone());
                }
                queue_results.push((pending.song, result));
                if failure.is_some() {
                    break;
                }
            }
            // Never prune the library while a queued save is unresolved.
            let result = match failure {
                Some(error) => Err(error),
                None => client.sync_library(&mut temp, None),
            };
            let _ = tx.send(SyncDone {
                original: songs,
                songs: temp.songs,
                queue_results,
                result,
            });
        });
    }

    fn poll_queue_retry(&mut self, ctx: &egui::Context) {
        if self.outbox.is_empty()
            || !self.outbox_ready
            || self.queue_retry_paused
            || self.screenshot_path.is_some()
        {
            return;
        }
        let interval = Duration::from_secs(60);
        if self.last_queue_retry.elapsed() < interval {
            ctx.request_repaint_after(interval.saturating_sub(self.last_queue_retry.elapsed()));
            return;
        }
        if self.syncing
            || self.save_sync_rx.is_some()
            || self.delete_rx.is_some()
            || self.conflict_dialog.is_some()
        {
            ctx.request_repaint_after(Duration::from_secs(2));
            return;
        }
        self.last_queue_retry = Instant::now();
        let config = self.store.load_sync_config();
        let device_file = self.store.paths.device_file();
        if !load_device_auth(&device_file, &config.base_url).is_paired() {
            ctx.request_repaint_after(interval);
            return;
        }
        let pending = self.outbox[0].clone();
        let sent_song = pending.song.clone();
        let song_id = sent_song.id.clone();
        let (tx, rx) = mpsc::channel();
        self.save_sync_rx = Some(rx);
        thread::spawn(move || {
            let mut client = SongApiClient::new(&config.base_url, &device_file);
            let result = mph_core::sync_activity::send_pending(&mut client, &pending);
            let _ = tx.send(SaveSyncMessage {
                song_id,
                sent_song,
                result,
                background_retry: true,
            });
        });
    }

    fn open_pair_dialog(&mut self) {
        let config = self.store.load_sync_config();
        let device = load_device_auth(&self.store.paths.device_file(), &config.base_url);
        let paired_name = if device.is_paired() {
            Some(if device.device_name.trim().is_empty() {
                "this computer".to_string()
            } else {
                device.device_name.clone()
            })
        } else {
            None
        };
        let machine = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into());
        self.pair_dialog = Some(PairDialog {
            code: String::new(),
            device_name: machine,
            error: None,
            busy: false,
            paired_name,
        });
    }

    fn unpair_device(&mut self) {
        let config = self.store.load_sync_config();
        let device_file = self.store.paths.device_file();
        let base_url = config.base_url.clone();
        clear_device_auth(&device_file);
        self.refresh_sync_status();
        self.status_message = "Device unpaired".into();
        thread::spawn(move || {
            let mut client = SongApiClient::new(&base_url, &device_file);
            client.unpair();
        });
    }

    fn poll_async(&mut self, ctx: &egui::Context) {
        let mut pending = false;
        match self.delete_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok((song, result))) => {
                self.delete_rx = None;
                match result {
                    Ok(()) => self.finish_song_deletion(song),
                    Err(error) => {
                        self.notice = Some(("Delete failed".into(), error.to_string()));
                        self.status_message = "Song was not deleted locally.".into();
                    }
                }
            }
            Some(Err(mpsc::TryRecvError::Empty)) => pending = true,
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.delete_rx = None;
                self.notice = Some((
                    "Delete failed".into(),
                    "The delete request stopped unexpectedly. Refresh before retrying.".into(),
                ));
            }
            None => {}
        }
        let sync_message = self.sync_rx.as_ref().map(|rx| rx.try_recv());
        match sync_message {
            Some(Ok(done)) => {
                self.sync_rx = None;
                self.syncing = false;
                self.refresh_sync_status();
                for (sent_song, result) in done.queue_results {
                    if let Ok(remote) = result {
                        self.acknowledge_song(&sent_song, &remote);
                    } else {
                        self.handle_save_sync(SaveSyncMessage {
                            song_id: sent_song.id.clone(),
                            sent_song,
                            result,
                            background_retry: false,
                        });
                    }
                }
                match &done.result {
                    Ok(summary) => {
                        let complete = summary.failures.is_empty() && !summary.needs_pairing;
                        let detail = if summary.failures.is_empty() {
                            summary.describe()
                        } else {
                            format!("{}\n{}", summary.describe(), summary.failures.join("\n"))
                        };
                        self.record_sync_activity("Library sync", complete, &detail);
                        self.toast(
                            if summary.needs_pairing {
                                "Pairing required"
                            } else if complete {
                                "Sync complete"
                            } else {
                                "Sync finished with errors"
                            },
                            &summary.describe(),
                            !complete && !summary.needs_pairing,
                        );
                    }
                    Err(error) => {
                        self.record_sync_activity("Library sync", false, &error.to_string())
                    }
                }
                match done.result {
                    Ok(summary) => {
                        let removed_ids: std::collections::HashSet<_> = done
                            .original
                            .iter()
                            .filter(|original| {
                                !done.songs.iter().any(|song| song.id == original.id)
                            })
                            .map(|song| song.id.clone())
                            .collect();
                        if !removed_ids.is_empty() {
                            let backup = self
                                .store
                                .paths
                                .local_data_dir
                                .join(format!("library-before-cleanup-{}.json", new_id()));
                            let result = serde_json::to_vec_pretty(&self.data)
                                .map_err(|e| e.to_string())
                                .and_then(|bytes| {
                                    std::fs::create_dir_all(&self.store.paths.local_data_dir)
                                        .and_then(|_| std::fs::write(&backup, bytes))
                                        .map_err(|e| e.to_string())
                                });
                            if result.is_ok() {
                                let selected_id = self
                                    .selected_song
                                    .and_then(|i| self.data.songs.get(i))
                                    .map(|s| s.id.clone());
                                self.data.songs.retain(|song| {
                                    if !removed_ids.contains(&song.id)
                                        || (self.dirty && self.editing.id == song.id)
                                    {
                                        return true;
                                    }
                                    done.original
                                        .iter()
                                        .find(|s| s.id == song.id)
                                        .is_none_or(|original| original != song)
                                });
                                let remaining: std::collections::HashSet<_> =
                                    self.data.songs.iter().map(|s| s.id.as_str()).collect();
                                for item in &mut self.data.agenda {
                                    if item
                                        .song_id
                                        .as_deref()
                                        .is_some_and(|id| !remaining.contains(id))
                                    {
                                        item.song_id = None;
                                    }
                                }
                                self.selected_song = selected_id
                                    .and_then(|id| self.data.songs.iter().position(|s| s.id == id));
                                self.toast("Library cleaned", "Removed missing or duplicate songs. A backup was saved in the library folder.", false);
                            } else {
                                self.notice = Some((
                                    "Cleanup skipped".into(),
                                    "Could not save a backup. Existing songs were kept.".into(),
                                ));
                            }
                        }
                        // Apply results only where the local song still matches the
                        // snapshot sent to the server. Preserve edits made meanwhile.
                        for incoming in done.songs {
                            if let Some(original) =
                                done.original.iter().find(|s| s.id == incoming.id)
                            {
                                if let Some(local) =
                                    self.data.songs.iter_mut().find(|s| s.id == incoming.id)
                                {
                                    if local == original {
                                        *local = incoming;
                                    } else if local.source_id.is_none() {
                                        local.source_id = incoming.source_id;
                                    }
                                }
                            } else if !self.data.songs.iter().any(|s| {
                                s.id == incoming.id
                                    || (incoming.source_id.is_some()
                                        && s.source_id == incoming.source_id)
                            }) {
                                self.data.songs.push(incoming);
                            }
                        }
                        self.rebuild_title_cache();
                        if let Some(index) = self.selected_song {
                            if !self.dirty && index < self.data.songs.len() {
                                self.editing = self.data.songs[index].clone();
                                self.rebuild_deck();
                            }
                        }
                        if let Err(error) = self.store.save(&self.data) {
                            self.notice = Some(("Save failed".into(), error.to_string()));
                        }
                        if let Err(error) = self.store.save_agenda(&self.data.agenda) {
                            self.notice = Some(("Agenda save failed".into(), error.to_string()));
                        }
                        self.apply_filter();
                        self.status_message =
                            format!("{} · {}", self.sync_status, summary.describe());
                    }
                    Err(error) => {
                        if matches!(error, ApiError::Unauthorized) {
                            self.queue_retry_paused = true;
                            self.status_message = "Pair this device to sync.".into();
                            self.toast(
                                "Pairing required",
                                "Please pair this device to sync.",
                                false,
                            );
                        } else {
                            self.status_message = "Sync failed".into();
                            self.notice = Some(("Cloud sync".into(), error.to_string()));
                        }
                    }
                }
            }
            Some(Err(mpsc::TryRecvError::Empty)) => pending = true,
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.sync_rx = None;
                self.syncing = false;
            }
            None => {}
        }

        let save_message = self.save_sync_rx.as_ref().map(|rx| rx.try_recv());
        match save_message {
            Some(Ok(message)) => {
                self.save_sync_rx = None;
                self.handle_save_sync(message);
            }
            Some(Err(mpsc::TryRecvError::Empty)) => pending = true,
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.save_sync_rx = None,
            None => {}
        }

        let pair_message = self.pair_rx.as_ref().map(|rx| rx.try_recv());
        match pair_message {
            Some(Ok(result)) => {
                self.pair_rx = None;
                if let Some(dialog) = self.pair_dialog.as_mut() {
                    dialog.busy = false;
                }
                match result {
                    Ok(()) => {
                        self.pair_dialog = None;
                        self.refresh_sync_status();
                        self.status_message = "Device paired".into();
                        self.start_sync();
                    }
                    Err(message) => {
                        if let Some(dialog) = self.pair_dialog.as_mut() {
                            dialog.error = Some(message);
                        }
                    }
                }
            }
            Some(Err(mpsc::TryRecvError::Empty)) => pending = true,
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.pair_rx = None;
                if let Some(dialog) = self.pair_dialog.as_mut() {
                    dialog.busy = false;
                }
            }
            None => {}
        }

        if pending {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn handle_save_sync(&mut self, message: SaveSyncMessage) {
        match message.result {
            Ok(remote) => {
                self.acknowledge_song(&message.sent_song, &remote);
                self.queue_retry_paused = false;
                if message.background_retry {
                    self.last_queue_retry = Instant::now()
                        .checked_sub(Duration::from_secs(60))
                        .unwrap_or_else(Instant::now);
                }
                self.record_sync_activity("Song save", true, &remote.title);
                self.status_message =
                    format!("Saved {} · synced", display_title(&self.editing.title));
            }
            Err(ApiError::Conflict { error, server_song }) => {
                self.queue_retry_paused = true;
                self.record_sync_activity("Song save", false, "Conflict requires review.");
                if let Some(song) = self
                    .data
                    .songs
                    .iter()
                    .find(|song| song.id == message.song_id)
                {
                    let mut api = to_api_song(song, None);
                    api.id = song.source_id.clone().unwrap_or_default();
                    api.expected_updated_at = None;
                    self.conflict_dialog = Some(ConflictDialog {
                        song_id: song.id.clone(),
                        api,
                        server_song,
                        error: Some(error),
                    });
                    self.status_message = "Conflict: choose which version to keep".into();
                }
            }
            Err(ApiError::Duplicate { title, .. }) => {
                self.queue_retry_paused = true;
                self.record_sync_activity("Song save", false, &format!("Duplicate: {title}"));
                self.status_message = format!("Saved locally · duplicate blocked: {title}");
                self.notice = Some((
                    "Duplicate blocked by the server".into(),
                    format!(
                        "This song already exists on the website as \"{title}\". Nothing was overwritten. Rename the song or merge it manually."
                    ),
                ));
            }
            Err(ApiError::Unauthorized) => {
                self.queue_retry_paused = true;
                self.status_message = "Saved locally · pairing required".into();
                self.record_sync_activity("Song save", false, "Pairing required.");
                if !self.syncing {
                    self.toast(
                        "Pairing required",
                        "Please pair this device to sync.",
                        false,
                    );
                }
            }
            Err(error) => {
                self.status_message = format!("Saved locally · {error}");
                if !matches!(error, ApiError::Network(_)) {
                    self.queue_retry_paused = true;
                }
                self.record_sync_activity("Song save", false, &error.to_string());
                if !message.background_retry {
                    self.toast(
                        "Saved offline",
                        "The song is queued for retry when the connection is available.",
                        false,
                    );
                }
            }
        }
    }

    fn show_pair_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.pair_dialog.as_ref() else {
            return;
        };
        let mut code = dialog.code.clone();
        let mut device_name = dialog.device_name.clone();
        let error = dialog.error.clone();
        let busy = dialog.busy;
        let paired_name = dialog.paired_name.clone();
        let mut close = false;
        let mut submit = false;
        let mut unpair = false;
        egui::Window::new("Pair device")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.add_space(4.0);
                if let Some(name) = &paired_name {
                    ui.label(
                        RichText::new(format!("This machine is paired as \"{name}\"."))
                            .size(13.0)
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Unpair locally, or revoke this machine on the website under Admin > Devices.")
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                } else {
                    ui.label(
                        RichText::new("Generate a one-time code on the website, then enter it here. New songs will sync with a secure device token.")
                            .size(12.5)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("PAIRING CODE").font(theme::bold(10.5)).color(theme::TEXT_SECONDARY));
                    let response = ui.add_enabled(
                        !busy,
                        egui::TextEdit::singleline(&mut code)
                            .hint_text("Code from the website")
                            .desired_width(f32::INFINITY),
                    );
                    if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        submit = true;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("DEVICE NAME").font(theme::bold(10.5)).color(theme::TEXT_SECONDARY));
                    ui.add_enabled(
                        !busy,
                        egui::TextEdit::singleline(&mut device_name)
                            .hint_text("Name shown in Admin > Devices")
                            .desired_width(f32::INFINITY),
                    );
                }
                if let Some(error) = &error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(error).size(12.0).color(Color32::from_rgb(190, 70, 60)));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if paired_name.is_some() {
                        if ribbon_ui::compact_button_styled(ui, None, "Unpair", 76.0, 28.0, "Forget the device token", false, false) {
                            unpair = true;
                        }
                    } else {
                        let can_pair = !busy && !code.trim().is_empty();
                        if ui.add_enabled(can_pair, egui::Button::new("Pair")).clicked() {
                            submit = true;
                        }
                        if busy {
                            ui.spinner();
                        }
                    }
                    if ribbon_ui::compact_button_styled(ui, None, "Close", 64.0, 28.0, "Close this dialog", false, false) {
                        close = true;
                    }
                });
            });
        if let Some(dialog) = self.pair_dialog.as_mut() {
            dialog.code = code;
            dialog.device_name = device_name;
        }
        if submit && !self.pair_dialog.as_ref().is_some_and(|dialog| dialog.busy) {
            let code = self
                .pair_dialog
                .as_ref()
                .map(|dialog| dialog.code.trim().to_string())
                .unwrap_or_default();
            let device_name = self
                .pair_dialog
                .as_ref()
                .map(|dialog| dialog.device_name.trim().to_string())
                .unwrap_or_default();
            if !code.is_empty() {
                let config = self.store.load_sync_config();
                let device_file = self.store.paths.device_file();
                let base_url = config.base_url.clone();
                let (tx, rx) = mpsc::channel();
                self.pair_rx = Some(rx);
                if let Some(dialog) = self.pair_dialog.as_mut() {
                    dialog.busy = true;
                    dialog.error = None;
                }
                thread::spawn(move || {
                    let mut client = SongApiClient::new(&base_url, &device_file);
                    let result = client.pair(&code, &device_name);
                    let _ = tx.send(result);
                });
            }
        }
        if unpair {
            self.unpair_device();
            close = true;
        }
        if close {
            self.pair_dialog = None;
        }
    }

    fn show_conflict_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.conflict_dialog.as_ref() else {
            return;
        };
        let title = self
            .data
            .songs
            .iter()
            .find(|song| song.id == dialog.song_id)
            .map(|song| song.title.clone())
            .unwrap_or_else(|| "Song".into());
        let error = dialog.error.clone();
        let server_time = dialog
            .server_song
            .as_ref()
            .map(|song| song.updated_at.clone())
            .unwrap_or_else(|| "unknown".into());
        let mut action: Option<&'static str> = None;
        egui::Window::new("Conflict")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 60.0).clamp(300.0, 820.0));
                ui.label(
                    RichText::new(format!(
                        "\"{}\" was edited on the website more recently.",
                        display_title(&title)
                    ))
                    .font(theme::bold(13.0))
                    .color(theme::TEXT_PRIMARY),
                );
                if let Some(error) = &error {
                    ui.label(RichText::new(error).size(12.0).color(theme::TEXT_SECONDARY));
                }
                ui.label(
                    RichText::new(format!("Web version updated: {server_time}"))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(8.0);
                ui.columns(2, |columns| {
                    let web = dialog.server_song.as_ref();
                    for (index, column) in columns.iter_mut().enumerate() {
                        let (heading, name, lyrics, other) = if index == 0 {
                            (
                                "Local version",
                                dialog.api.title.as_str(),
                                Some(dialog.api.lyrics.as_str()),
                                web.map(|s| s.lyrics.as_str()),
                            )
                        } else {
                            (
                                "Web version",
                                web.map_or("", |s| s.title.as_str()),
                                web.map(|s| s.lyrics.as_str()),
                                Some(dialog.api.lyrics.as_str()),
                            )
                        };
                        column.label(
                            RichText::new(heading)
                                .font(theme::bold(13.0))
                                .color(theme::TEXT_PRIMARY),
                        );
                        column.label(name);
                        ScrollArea::vertical()
                            .id_salt(("conflict_lyrics", index))
                            .max_height(300.0)
                            .show(column, |ui| {
                                if let Some(lyrics) = lyrics {
                                    let other_lines: std::collections::HashSet<_> =
                                        other.unwrap_or("").lines().collect();
                                    for line in lyrics.lines() {
                                        let color =
                                            if !line.is_empty() && !other_lines.contains(line) {
                                                theme::ACCENT_DARK
                                            } else {
                                                theme::TEXT_PRIMARY
                                            };
                                        ui.label(
                                            RichText::new(if line.is_empty() { " " } else { line })
                                                .color(color),
                                        );
                                    }
                                } else {
                                    ui.label("Web copy unavailable.");
                                }
                            });
                    }
                });
                ui.separator();
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Overwrite web",
                        108.0,
                        28.0,
                        "Keep my version and replace the web song",
                        false,
                        false,
                    ) {
                        action = Some("overwrite");
                    }
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Take web version",
                        116.0,
                        28.0,
                        "Discard my changes and load the website version",
                        false,
                        false,
                    ) {
                        action = Some("take");
                    }
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Keep editing",
                        94.0,
                        28.0,
                        "Close this dialog to merge by hand",
                        false,
                        false,
                    ) {
                        action = Some("keep");
                    }
                });
            });
        match action {
            Some("overwrite") => {
                if let Some(dialog) = self.conflict_dialog.take() {
                    let config = self.store.load_sync_config();
                    let device_file = self.store.paths.device_file();
                    let base_url = config.base_url.clone();
                    let song_id = dialog.song_id.clone();
                    let dialog_song = self.data.songs.iter().find(|s| s.id == song_id).cloned();
                    let Some(dialog_song) = dialog_song else {
                        return;
                    };
                    let source_id = dialog.api.id.clone();
                    let mut api = dialog.api.clone();
                    api.expected_updated_at = None;
                    let (tx, rx) = mpsc::channel();
                    self.save_sync_rx = Some(rx);
                    self.status_message = "Overwriting web version...".into();
                    thread::spawn(move || {
                        let mut client = SongApiClient::new(&base_url, &device_file);
                        let result = client.update_song(&source_id, &api);
                        let _ = tx.send(SaveSyncMessage {
                            song_id,
                            sent_song: dialog_song,
                            result,
                            background_retry: false,
                        });
                    });
                }
            }
            Some("take") => {
                if let Some(dialog) = self.conflict_dialog.take() {
                    if let Some(server) = dialog.server_song.clone() {
                        self.apply_server_song(&dialog.song_id, &server);
                        self.status_message =
                            "Loaded web version · your changes were discarded".into();
                    } else {
                        self.notice = Some((
                            "Take web version".into(),
                            "The server did not send its song copy. Try Sync now.".into(),
                        ));
                    }
                }
            }
            Some(_) => {
                self.conflict_dialog = None;
                self.queue_retry_paused = true;
                self.status_message = "Conflict · merge by hand and save again".into();
            }
            None => {}
        }
    }

    fn apply_server_song(&mut self, song_id: &str, server: &ApiSong) {
        if let Some(song) = self.data.songs.iter_mut().find(|song| song.id == song_id) {
            apply_api_song(song, server);
            let updated = song.clone();
            if let Some(index) = self.selected_song {
                if self
                    .data
                    .songs
                    .get(index)
                    .is_some_and(|song| song.id == updated.id)
                {
                    self.editing = updated;
                    self.dirty = false;
                    self.selected_slide =
                        self.selected_slide.min(self.deck_len().saturating_sub(1));
                    self.rebuild_deck();
                }
            }
            if let Err(error) = self.store.save(&self.data) {
                self.notice = Some(("Save failed".into(), error.to_string()));
            } else {
                let mut queue = self.outbox.clone();
                queue.retain(|p| p.song.id != song_id);
                self.persist_outbox(queue);
                self.queue_retry_paused = false;
                self.record_sync_activity("Conflict resolved", true, "Loaded the web version.");
            }
            self.apply_filter();
        }
    }

    fn show_sync_history(&mut self, ctx: &egui::Context) {
        if !self.history_open {
            return;
        }
        let mut open = true;
        let mut retry = false;
        egui::Window::new("Sync history")
            .open(&mut open)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(format!("{} song(s) waiting to sync", self.outbox.len()));
                if ui
                    .add_enabled(!self.outbox.is_empty(), egui::Button::new("Sync now"))
                    .clicked()
                {
                    retry = true;
                }
                ui.separator();
                ScrollArea::vertical().max_height(350.0).show(ui, |ui| {
                    if self.sync_history.is_empty() {
                        ui.label("No sync activity yet.");
                    }
                    for entry in self.sync_history.iter().rev() {
                        let status = if entry.success { "Success" } else { "Failed" };
                        ui.label(
                            RichText::new(format!("{status} · {} · {}", entry.operation, entry.at))
                                .strong(),
                        );
                        ui.label(&entry.detail);
                        ui.separator();
                    }
                });
            });
        self.history_open = open;
        if retry {
            self.start_sync();
        }
    }

    fn show_sync_overlay(&self, ctx: &egui::Context) {
        if !self.syncing {
            return;
        }
        egui::Modal::new(egui::Id::unique("sync_progress"))
            .backdrop_color(Color32::from_black_alpha(120))
            .frame(
                Frame::new()
                    .fill(theme::SURFACE)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(24.0));
                    ui.label(
                        RichText::new("Syncing song library")
                            .font(theme::bold(16.0))
                            .color(theme::TEXT_PRIMARY),
                    );
                });
                ui.label("Connecting to the website and updating songs…");
                ui.add_space(8.0);
                let (rect, _) = ui.allocate_exact_size(vec2(300.0, 6.0), Sense::hover());
                ui.painter().rect_filled(rect, 3.0, theme::ACCENT_LIGHT);
                let phase = ctx.input(|i| i.time) % 1.5 / 1.5;
                let x = rect.left() + (rect.width() + 75.0) * phase as f32 - 75.0;
                let bar = egui::Rect::from_min_max(
                    pos2(x.max(rect.left()), rect.top()),
                    pos2((x + 75.0).min(rect.right()), rect.bottom()),
                );
                if bar.is_positive() {
                    ui.painter().rect_filled(bar, 3.0, theme::ACCENT_DARK);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    // ------------------------------------------------------------------
    // Service agenda
    // ------------------------------------------------------------------

    fn persist_agenda(&mut self) {
        if let Err(error) = self.store.save_agenda(&self.data.agenda) {
            self.notice = Some((
                "Agenda save failed".into(),
                format!("The service agenda could not be saved.\n\n{error}"),
            ));
        }
    }

    fn add_current_song_to_agenda(&mut self) {
        self.commit_editing();
        let name = if self.editing.title.trim().is_empty() {
            "Untitled song".to_string()
        } else {
            self.editing.title.trim().to_string()
        };
        let song_id = self
            .selected_song
            .and_then(|index| self.data.songs.get(index))
            .map(|song| song.id.clone());
        self.data.agenda.push(AgendaItem {
            id: new_id(),
            song_id,
            title: name,
            lyrics_snapshot: self.editing.lyrics.clone(),
        });
        self.agenda_selected = Some(self.data.agenda.len() - 1);
        self.persist_agenda();
        self.status_message = "Added song to agenda".into();
    }

    fn selected_verse_range(&self) -> Range<usize> {
        if let Some(range) = self.verse_selection.clone() {
            let max = self.bible_matches.len();
            let start = range.start.min(max);
            let end = range.end.min(max).max(start);
            if start < end {
                return start..end;
            }
        }
        let index = self
            .selected_slide
            .min(self.bible_matches.len().saturating_sub(1));
        if self.bible_matches.is_empty() {
            0..0
        } else {
            index..index + 1
        }
    }

    fn bible_verses_title(&self, verses: &[BibleVerse]) -> String {
        let bible_name = self
            .data
            .bibles
            .get(self.bible_index)
            .map(|bible| bible.name.as_str())
            .unwrap_or("Bible");
        format_bible_verses_title(verses, bible_name)
    }

    fn add_selected_verse_to_agenda(&mut self) {
        if self.data.bibles.is_empty() {
            self.notice = Some((
                "Bible".into(),
                "Choose or import a Bible translation first.".into(),
            ));
            return;
        }
        if self.bible_matches.is_empty() {
            self.status_message = "Select a verse before adding it to the agenda.".into();
            return;
        }
        let range = self.selected_verse_range();
        let verses: Vec<BibleVerse> = self.bible_matches[range].to_vec();
        let title = self.bible_verses_title(&verses);
        let snapshot = verses
            .iter()
            .map(|verse| format!("{}\n{}", verse.text, verse.reference()))
            .collect::<Vec<_>>()
            .join("\n\n");
        self.data.agenda.push(AgendaItem {
            id: new_id(),
            song_id: None,
            title: title.clone(),
            lyrics_snapshot: snapshot,
        });
        self.agenda_selected = Some(self.data.agenda.len() - 1);
        self.persist_agenda();
        self.status_message = format!("Added {title} to agenda");
    }

    fn remove_agenda_item(&mut self) {
        let Some(index) = self.agenda_selected else {
            return;
        };
        if index >= self.data.agenda.len() {
            self.agenda_selected = None;
            return;
        }
        self.data.agenda.remove(index);
        self.agenda_selected = if self.data.agenda.is_empty() {
            None
        } else {
            Some(index.min(self.data.agenda.len() - 1))
        };
        self.persist_agenda();
        self.status_message = "Removed agenda item".into();
    }

    fn move_agenda_item(&mut self, delta: i32) {
        let Some(index) = self.agenda_selected else {
            return;
        };
        let target = index as i32 + delta;
        if target < 0 || target as usize >= self.data.agenda.len() {
            return;
        }
        let target = target as usize;
        self.data.agenda.swap(index, target);
        self.agenda_selected = Some(target);
        self.persist_agenda();
        self.status_message = "Reordered agenda".into();
    }

    fn update_agenda_item(&mut self) {
        let Some(index) = self.agenda_selected else {
            return;
        };
        if index >= self.data.agenda.len() {
            return;
        }
        let bible_update = if self.workspace == Workspace::Bible {
            let range = self.selected_verse_range();
            if range.is_empty() {
                self.status_message = "Select a verse before updating the agenda.".into();
                return;
            }
            let verses = self.bible_matches[range].to_vec();
            let title = self.bible_verses_title(&verses);
            let snapshot = verses
                .iter()
                .map(|verse| format!("{}\n{}", verse.text, verse.reference()))
                .collect::<Vec<_>>()
                .join("\n\n");
            Some((title, snapshot))
        } else {
            None
        };
        let Some(item) = self.data.agenda.get_mut(index) else {
            return;
        };
        if let Some((title, snapshot)) = bible_update {
            item.title = title;
            item.lyrics_snapshot = snapshot;
            item.song_id = None;
            self.persist_agenda();
            self.status_message = "Updated agenda item".into();
            return;
        }
        item.title = if self.editing.title.trim().is_empty() {
            "Untitled song".to_string()
        } else {
            self.editing.title.trim().to_string()
        };
        item.lyrics_snapshot = self.editing.lyrics.clone();
        item.song_id = self
            .selected_song
            .and_then(|song_index| self.data.songs.get(song_index))
            .map(|song| song.id.clone());
        self.persist_agenda();
        self.status_message = "Updated agenda item".into();
    }

    fn load_agenda_item(&mut self, index: usize) {
        let Some(item) = self.data.agenda.get(index).cloned() else {
            return;
        };
        self.agenda_selected = Some(index);
        if self.workspace == Workspace::Bible {
            let current_id = self
                .data
                .bibles
                .get(self.bible_index)
                .map(|bible| bible.id.clone());
            if let Some(resolved) =
                resolve_agenda_reference(&self.data.bibles, &item.title, current_id.as_deref())
            {
                self.bible_index = resolved.bible_index;
                self.bible_reference = resolved.reference_text;
                self.go_to_bible_reference();
                self.status_message = format!("Loaded {}", item.title);
                return;
            }
        }
        self.selected_song = item
            .song_id
            .as_ref()
            .and_then(|id| self.data.songs.iter().position(|song| &song.id == id));
        let mut song = self
            .selected_song
            .and_then(|song_index| self.data.songs.get(song_index))
            .cloned()
            .unwrap_or_default();
        song.title = item.title.clone();
        song.lyrics = item.lyrics_snapshot.clone();
        self.editing = song;
        self.dirty = false;
        self.selected_slide = 0;
        self.selected_range = None;
        self.rebuild_deck();
        self.stage_mode = StageMode::Slide;
        self.transition_started = Instant::now();
        if self.workspace == Workspace::Bible {
            self.workspace = Workspace::Songs;
        }
        self.status_message = format!("Loaded from Service Agenda · {}", item.title);
    }

    fn save_agenda_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Save service agenda")
            .add_filter("MPH Songs agenda", &["mphagenda"])
            .add_filter("JSON files", &["json"])
            .set_file_name("ServiceAgenda.mphagenda")
            .save_file()
        else {
            return;
        };
        let path = if path.extension().is_none() {
            path.with_extension("mphagenda")
        } else {
            path
        };
        match serde_json::to_string_pretty(&self.data.agenda)
            .map_err(|error| error.to_string())
            .and_then(|json| std::fs::write(&path, json).map_err(|error| error.to_string()))
        {
            Ok(()) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.status_message = format!("Agenda saved · {name}");
            }
            Err(error) => {
                self.notice = Some((
                    "Agenda save failed".into(),
                    format!("The agenda could not be saved.\n\n{error}"),
                ));
            }
        }
    }

    fn open_agenda_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open service agenda")
            .add_filter("MPH Songs agenda or JSON", &["mphagenda", "json"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.notice = Some((
                    "Agenda import failed".into(),
                    format!("The agenda could not be imported.\n\n{error}"),
                ));
                return;
            }
        };
        let parsed = (|| -> Result<Vec<AgendaItem>, String> {
            let value: serde_json::Value =
                serde_json::from_str(&text).map_err(|error| error.to_string())?;
            let items_value = if value.is_array() {
                value
            } else if let Some(items) = value.get("items") {
                items.clone()
            } else {
                return Err("This file does not contain a service agenda.".into());
            };
            let items: Vec<AgendaItem> = serde_json::from_value(items_value)
                .map_err(|error| format!("The agenda file contains an invalid item: {error}"))?;
            if items.is_empty() || items.iter().any(|item| item.title.trim().is_empty()) {
                return Err("The agenda file contains an invalid item or no agenda data.".into());
            }
            Ok(items)
        })();
        let imported = match parsed {
            Ok(items) => items,
            Err(message) => {
                self.notice = Some((
                    "Agenda import failed".into(),
                    format!("The agenda could not be imported.\n\n{message}"),
                ));
                return;
            }
        };
        let replace = if self.data.agenda.is_empty() {
            true
        } else {
            match rfd::MessageDialog::new()
                .set_title("Open service agenda")
                .set_description("Replace the current agenda with this file?\n\nYes: replace · No: append imported items · Cancel: keep current agenda")
                .set_buttons(rfd::MessageButtons::YesNoCancel)
                .show()
            {
                rfd::MessageDialogResult::Yes => true,
                rfd::MessageDialogResult::No => false,
                _ => return,
            }
        };
        let normalized: Vec<AgendaItem> = imported
            .into_iter()
            .map(|item| AgendaItem {
                id: new_id(),
                song_id: item
                    .song_id
                    .filter(|id| self.data.songs.iter().any(|song| &song.id == id)),
                title: item.title.trim().to_string(),
                lyrics_snapshot: item.lyrics_snapshot,
            })
            .collect();
        let count = normalized.len();
        if replace {
            self.data.agenda.clear();
            self.data.agenda.extend(normalized);
            self.agenda_selected = if count > 0 { Some(0) } else { None };
        } else {
            self.agenda_selected = Some(self.data.agenda.len());
            self.data.agenda.extend(normalized);
        }
        self.persist_agenda();
        self.status_message = format!("Opened {count} agenda item(s)");
    }

    fn show_agenda_section(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Service agenda")
                    .font(theme::bold(13.0))
                    .color(theme::TEXT_PRIMARY),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} item{}",
                        self.data.agenda.len(),
                        if self.data.agenda.len() == 1 { "" } else { "s" }
                    ))
                    .size(10.5)
                    .color(theme::TEXT_TERTIARY),
                );
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "+ Add verses",
                82.0,
                24.0,
                "Add the selected Bible verse or range to the agenda",
                true,
                false,
            ) {
                self.add_selected_verse_to_agenda();
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Update",
                54.0,
                24.0,
                "Replace the selected item with the current editor content",
                false,
                false,
            ) {
                self.update_agenda_item();
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Remove",
                56.0,
                24.0,
                "Remove the selected agenda item",
                false,
                false,
            ) {
                self.remove_agenda_item();
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Up",
                34.0,
                24.0,
                "Move the selected item up",
                false,
                false,
            ) {
                self.move_agenda_item(-1);
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Down",
                42.0,
                24.0,
                "Move the selected item down",
                false,
                false,
            ) {
                self.move_agenda_item(1);
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Save...",
                48.0,
                24.0,
                "Save the agenda to a file",
                false,
                false,
            ) {
                self.save_agenda_dialog();
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Open Agenda",
                86.0,
                24.0,
                "Open a saved agenda file",
                false,
                false,
            ) {
                self.open_agenda_dialog();
            }
        });
        let items: Vec<(usize, String)> = self
            .data
            .agenda
            .iter()
            .enumerate()
            .map(|(index, item)| (index, item.title.clone()))
            .collect();
        let mut clicked = None;
        ScrollArea::vertical()
            .id_salt("song_agenda_list")
            .max_height(150.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if items.is_empty() {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("The agenda is empty.")
                            .size(11.5)
                            .color(theme::TEXT_SECONDARY),
                    );
                }
                for (index, title) in &items {
                    let selected = self.agenda_selected == Some(*index);
                    if ui
                        .selectable_label(
                            selected,
                            RichText::new(format!("{}. {}", index + 1, display_title(title)))
                                .size(12.0),
                        )
                        .clicked()
                    {
                        clicked = Some(*index);
                    }
                }
            });
        if let Some(index) = clicked {
            self.load_agenda_item(index);
        }
    }

    // ------------------------------------------------------------------
    // Bundles, Bibles, and backgrounds
    // ------------------------------------------------------------------

    fn export_library_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export library")
            .add_filter("MPH library bundle", &["mphbundle"])
            .set_file_name("MPH_library.mphbundle")
            .save_file()
        else {
            return;
        };
        let path = if path.extension().is_none() {
            path.with_extension("mphbundle")
        } else {
            path
        };
        match export_bundle(&self.data, &path) {
            Ok(()) => {
                self.status_message = format!("Exported library · {}", path.display());
                self.notice = Some((
                    "Library exported".into(),
                    format!("Library exported to:\n{}", path.display()),
                ));
            }
            Err(error) => {
                self.notice = Some(("Export failed".into(), error.to_string()));
            }
        }
    }

    fn import_library_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import library")
            .add_filter("MPH library bundle", &["mphbundle"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        let confirm = rfd::MessageDialog::new()
            .set_title("Import library")
            .set_description("Importing replaces the current songs, Bibles, agenda, and backgrounds on this computer. Continue?")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if !matches!(confirm, rfd::MessageDialogResult::Yes) {
            return;
        }
        match import_bundle(&path, &self.store) {
            Ok(incoming) => {
                self.data.songs = incoming.songs;
                self.data.agenda = incoming.agenda;
                self.data.bibles = incoming.bibles;
                self.data.backgrounds = incoming.backgrounds;
                self.data.background_preferences = incoming.background_preferences;
                let saved = self
                    .store
                    .save(&self.data)
                    .map_err(|error| error.to_string())
                    .and_then(|()| {
                        self.store
                            .save_agenda(&self.data.agenda)
                            .map_err(|error| error.to_string())
                    });
                self.dirty = false;
                self.selected_range = None;
                self.agenda_selected = None;
                self.bible_matches.clear();
                self.verse_selection = None;
                self.verse_select_anchor = None;
                self.verse_dragging = false;
                self.bible_deck = SlideDeck::default();
                self.rebuild_title_cache();
                self.apply_filter();
                if let Some(index) = self.filtered.first().copied() {
                    self.selected_song = Some(index);
                    self.editing = self.data.songs[index].clone();
                } else {
                    self.selected_song = None;
                    self.editing = Song::default();
                }
                self.selected_slide = 0;
                self.rebuild_deck();
                self.go_to_bible_reference();
                self.load_background_texture(ctx);
                match saved {
                    Ok(()) => {
                        self.status_message = format!("Imported {} songs", self.data.songs.len());
                        self.notice = Some((
                            "Library imported".into(),
                            "The library was imported successfully.".into(),
                        ));
                    }
                    Err(error) => {
                        self.notice = Some((
                            "Import saved partly".into(),
                            format!("The bundle was loaded in memory, but saving failed: {error}"),
                        ));
                    }
                }
            }
            Err(error) => {
                self.notice = Some(("Import failed".into(), error.to_string()));
            }
        }
    }

    fn import_bible_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import Bible translation")
            .add_filter("Bible files", &["json", "db", "vpc"])
            .add_filter("SQLite Bible database", &["db"])
            .add_filter("JSON Bible", &["json"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        let is_sqlite = path
            .extension()
            .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("db"));
        let result = if is_sqlite {
            self.store.import_sqlite_bible(&path)
        } else {
            self.store.import_bible(&path)
        };
        match result {
            Ok(bible) => {
                let name = bible.name.clone();
                let verses = bible.verses.len();
                self.data.bibles.push(bible);
                self.bible_index = self.data.bibles.len() - 1;
                if let Err(error) = self.store.save(&self.data) {
                    self.notice = Some(("Bible save failed".into(), error.to_string()));
                    return;
                }
                self.refresh_bible_books();
                self.go_to_bible_reference();
                self.status_message = format!("Imported {name} · {verses} verses");
            }
            Err(error) => {
                self.notice = Some((
                    "Bible import failed".into(),
                    format!("This Bible file could not be imported.\n\n{error}"),
                ));
            }
        }
    }

    fn import_background_dialog(&mut self, kind: &str, ctx: &egui::Context) {
        let filter_label = if kind == "Video" {
            "Video files"
        } else {
            "Image files"
        };
        let extensions: &[&str] = if kind == "Video" {
            &["mp4", "wmv", "avi", "mov", "m4v"]
        } else {
            &["jpg", "jpeg", "png", "bmp", "gif"]
        };
        let Some(files) = rfd::FileDialog::new()
            .set_title(format!("Import {} backgrounds", kind.to_lowercase()))
            .add_filter(filter_label, extensions)
            .add_filter("All files", &["*"])
            .pick_files()
        else {
            return;
        };
        let mut last: Option<BackgroundAsset> = None;
        let mut duplicates = Vec::new();
        let mut failures = Vec::new();
        for file in files {
            let name = file
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_default();
            if self.data.backgrounds.iter().any(|asset| {
                asset.kind.eq_ignore_ascii_case(kind)
                    && mph_core::store::media_files_equal(
                        &file,
                        std::path::Path::new(&asset.file_path),
                    )
                    .unwrap_or(false)
            }) {
                duplicates.push(name);
                continue;
            }
            match self.store.import_background(&file, kind) {
                Ok(asset) => {
                    self.data.backgrounds.push(asset.clone());
                    last = Some(asset);
                }
                Err(error) => failures.push(error.to_string()),
            }
        }
        if let Some(asset) = last {
            self.data.background_preferences.selected_background_id = Some(asset.id.clone());
            self.dirty = true;
            self.stage_mode = StageMode::Slide;
            self.transition_started = Instant::now();
            let _ = self.store.save(&self.data);
            self.load_background_texture(ctx);
            self.status_message = format!("Imported background · {}", asset.name);
        }
        let mut messages = Vec::new();
        if !duplicates.is_empty() {
            messages.push(format!(
                "Duplicates not allowed: {} already exists in the {} library.",
                duplicates.join(", "),
                kind.to_lowercase()
            ));
        }
        if !failures.is_empty() {
            messages.push(format!(
                "Some files could not be added: {}",
                failures.join("; ")
            ));
        }
        if !messages.is_empty() {
            self.notice = Some(("Background import".into(), messages.join("\n\n")));
        }
    }

    fn delete_selected_background(&mut self, kind: &str, ctx: &egui::Context) {
        let Some(id) = self
            .data
            .background_preferences
            .selected_background_id
            .clone()
        else {
            return;
        };
        let Some(asset) = self
            .data
            .backgrounds
            .iter()
            .find(|asset| asset.id == id && asset.kind.eq_ignore_ascii_case(kind))
            .cloned()
        else {
            return;
        };
        let confirm = rfd::MessageDialog::new()
            .set_title(format!("Delete {}", kind.to_lowercase()))
            .set_description(format!(
                "Delete \"{}\" from the library?\nThe file will be removed from the MPH Songs folder.",
                asset.name
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if !matches!(confirm, rfd::MessageDialogResult::Yes) {
            return;
        }
        self.data.backgrounds.retain(|item| item.id != id);
        self.data.background_preferences.selected_background_id = None;
        self.video_player = None;
        self.video_path = None;
        self.video_error = None;
        let _ = std::fs::remove_file(&asset.file_path);
        if let Err(error) = self.store.save(&self.data) {
            self.notice = Some(("Save failed".into(), error.to_string()));
        }
        self.load_background_texture(ctx);
        self.status_message = format!("Deleted background · {}", asset.name);
    }

    fn poll_video(&mut self, ctx: &egui::Context) {
        let Some(player) = self.video_player.as_ref() else {
            return;
        };
        if let Some(error) = player.error() {
            if self.video_error.as_deref() != Some(error.as_str()) {
                self.video_error = Some(error.clone());
                self.notice = Some(("Video playback".into(), error));
            }
            return;
        }
        self.video_error = None;
        if let Some(frame) = player.latest_frame() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [VIDEO_WIDTH, VIDEO_HEIGHT],
                frame.as_slice(),
            );
            if let Some(texture) = &mut self.background_texture {
                texture.set(image, egui::TextureOptions::LINEAR);
            } else {
                self.background_texture =
                    Some(ctx.load_texture("video-frame", image, egui::TextureOptions::LINEAR));
            }
        }
        if !player.is_paused() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn rebuild_deck(&mut self) {
        let auto_fit = self.data.background_preferences.auto_fit;
        self.song_deck =
            SlideDeck::from_lyrics(&self.editing.lyrics, self.max_lines, auto_fit, None);
        if self.selected_slide >= self.deck_len() {
            self.selected_slide = self.deck_len().saturating_sub(1);
        }
    }

    fn deck(&self) -> &SlideDeck {
        if self.workspace == Workspace::Bible {
            &self.bible_deck
        } else {
            &self.song_deck
        }
    }

    fn deck_len(&self) -> usize {
        if self.workspace == Workspace::Bible {
            self.bible_deck.slides.len()
        } else {
            self.song_deck.slides.len()
        }
    }

    fn current_slide_text(&self) -> String {
        self.deck()
            .slides
            .get(self.selected_slide)
            .cloned()
            .unwrap_or_default()
    }

    fn effective_slide_text(&self) -> String {
        if self.data.background_preferences.hide_text {
            String::new()
        } else {
            self.current_slide_text()
        }
    }

    fn set_slide(&mut self, index: usize) {
        let len = self.deck_len();
        if len == 0 {
            return;
        }
        self.selected_slide = index.min(len - 1);
        self.stage_mode = StageMode::Slide;
        self.transition_started = Instant::now();
    }

    fn next_slide(&mut self) {
        let len = self.deck_len();
        if len > 0 && self.selected_slide + 1 < len {
            self.set_slide(self.selected_slide + 1);
        }
    }

    fn previous_slide(&mut self) {
        if self.selected_slide > 0 {
            self.set_slide(self.selected_slide - 1);
        }
    }

    fn next_verse_slide(&mut self) {
        let next = self.deck().next_verse_slide(self.selected_slide);
        self.set_slide(next);
    }

    fn previous_verse_slide(&mut self) {
        let previous = self.deck().previous_verse_slide(self.selected_slide);
        self.set_slide(previous);
    }

    fn toggle_hide_text(&mut self) -> bool {
        // F3 only decides whether slide text is shown; it never changes the
        // stage. Backgrounds, videos and slide changes all leave the flag alone.
        let was = self.data.background_preferences.hide_text;
        self.data.background_preferences.hide_text = !was;
        !was
    }

    fn set_status(&mut self, text: &str) {
        self.status_message = text.to_string();
    }

    fn toggle_stage(&mut self, mode: StageMode) {
        self.stage_mode = if self.stage_mode == mode {
            StageMode::Slide
        } else {
            mode
        };
        self.transition_started = Instant::now();
        self.status_message = format!("Stage: {}", stage_label(self.stage_mode));
    }

    fn toggle_projector(&mut self) {
        self.projector_on = !self.projector_on;
        self.status_message = if self.projector_on {
            "Projector window open".into()
        } else {
            "Projector: off".into()
        };
    }

    fn load_background_texture(&mut self, ctx: &egui::Context) {
        let selected_id = self
            .data
            .background_preferences
            .selected_background_id
            .clone();
        self.loaded_background_id = selected_id.clone();
        let Some(id) = selected_id else {
            self.background_texture = None;
            self.video_player = None;
            self.video_path = None;
            self.video_error = None;
            return;
        };
        let Some(asset) = self
            .data
            .backgrounds
            .iter()
            .find(|asset| asset.id == id)
            .cloned()
        else {
            self.background_texture = None;
            self.video_player = None;
            self.video_path = None;
            self.video_error = None;
            return;
        };
        if asset.kind.eq_ignore_ascii_case("Video") {
            if self.video_path.as_deref() != Some(asset.file_path.as_str()) {
                self.background_texture = None;
                self.video_player = None;
                self.video_error = None;
                let loop_video = self.data.background_preferences.video_loop;
                self.video_player = Some(VideoPlayer::new(asset.file_path.clone(), loop_video));
                self.video_path = Some(asset.file_path.clone());
            }
            self.status_message = format!("Video background · {}", asset.name);
            return;
        }
        self.video_player = None;
        self.video_path = None;
        self.video_error = None;
        match image::open(&asset.file_path) {
            Ok(image) => {
                let mut rgba = image.to_rgba8();
                if rgba.width() > 1600 {
                    let height =
                        (rgba.height() as u64 * 1600 / rgba.width().max(1) as u64).max(1) as u32;
                    rgba = image::imageops::resize(
                        &rgba,
                        1600,
                        height,
                        image::imageops::FilterType::Triangle,
                    );
                }
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                self.background_texture = Some(ctx.load_texture(
                    format!("background-{id}"),
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            Err(error) => {
                self.background_texture = None;
                self.status_message = format!("Could not load background image: {error}");
            }
        }
    }

    fn go_to_bible_reference(&mut self) {
        if self.data.bibles.is_empty() {
            self.bible_matches.clear();
            self.bible_message = "No Bible translation is loaded.".into();
            self.bible_deck = SlideDeck::default();
            return;
        }
        self.bible_index = self.bible_index.min(self.data.bibles.len() - 1);
        let Some(reference) = parse_reference(&self.bible_reference) else {
            self.bible_matches.clear();
            self.bible_message = "Use a reference like John 3:16 or Psalm 23:1-6.".into();
            self.bible_deck = SlideDeck::default();
            return;
        };
        self.update_bible_navigation(&reference);
        let bible = &self.data.bibles[self.bible_index];
        let found = verses_in_reference(bible, &reference);
        if found.is_empty() {
            self.bible_matches.clear();
            self.bible_message = format!(
                "No verses found for {} in {}.",
                self.bible_reference.trim(),
                bible.name
            );
            self.bible_deck = SlideDeck::default();
            return;
        }
        let matches: Vec<BibleVerse> = found.into_iter().cloned().collect();
        let refs: Vec<&BibleVerse> = matches.iter().collect();
        let deck = SlideDeck::from_bible_verses(bible, &refs);
        self.bible_message = format!(
            "{} verse{} · {} ({})",
            matches.len(),
            if matches.len() == 1 { "" } else { "s" },
            reference_label(&reference),
            bible.name
        );
        self.bible_matches = matches;
        self.verse_selection = None;
        self.verse_select_anchor = None;
        self.verse_dragging = false;
        self.bible_deck = deck;
        self.selected_slide = 0;
        self.stage_mode = StageMode::Slide;
        self.transition_started = Instant::now();
    }

    /// Rebuilds the book and chapter lists from the current translation and
    /// marks `reference` as selected.
    fn update_bible_navigation(&mut self, reference: &BibleReference) {
        let Some(bible) = self.data.bibles.get(self.bible_index) else {
            self.bible_books.clear();
            self.bible_book = None;
            self.bible_chapters.clear();
            self.bible_chapter = None;
            return;
        };
        self.bible_books = book_names(bible);
        self.bible_book = find_book(bible, &reference.book)
            .map(str::to_string)
            .or_else(|| self.bible_books.first().cloned());
        self.scroll_bible_book_list();
        self.select_bible_chapter(reference.chapter);
    }

    /// Scrolls the book list so the selected book is visible.
    fn scroll_bible_book_list(&mut self) {
        const ROW_HEIGHT: f32 = 27.0;
        let offset = self
            .bible_book
            .as_ref()
            .and_then(|book| self.bible_books.iter().position(|name| name == book))
            .map(|index| ((index as f32) * ROW_HEIGHT - 70.0).max(0.0));
        self.bible_book_offset = offset;
    }

    fn select_bible_chapter(&mut self, chapter: i32) {
        let numbers = match self.data.bibles.get(self.bible_index) {
            Some(bible) => self
                .bible_book
                .as_deref()
                .map(|book| chapter_numbers(bible, book))
                .unwrap_or_default(),
            None => Vec::new(),
        };
        self.bible_chapters = numbers;
        self.bible_chapter = if self.bible_chapters.contains(&chapter) {
            Some(chapter)
        } else {
            self.bible_chapters.first().copied()
        };
        self.bible_verse_numbers = match (
            self.data.bibles.get(self.bible_index),
            self.bible_book.as_deref(),
            self.bible_chapter,
        ) {
            (Some(bible), Some(book), Some(chapter)) => {
                let mut numbers: Vec<_> = bible
                    .verses
                    .iter()
                    .filter(|v| v.book.eq_ignore_ascii_case(book) && v.chapter == chapter)
                    .map(|v| v.verse)
                    .collect();
                numbers.sort_unstable();
                numbers.dedup();
                numbers
            }
            _ => Vec::new(),
        };
    }

    /// Rebuilds both lists, keeping the current book and chapter when possible.
    fn refresh_bible_books(&mut self) {
        if let Some(reference) = parse_reference(&self.bible_reference) {
            self.update_bible_navigation(&reference);
            return;
        }
        match self.data.bibles.get(self.bible_index) {
            Some(bible) => {
                self.bible_books = book_names(bible);
                let keep = self
                    .bible_book
                    .clone()
                    .filter(|book| self.bible_books.iter().any(|name| name == book));
                self.bible_book = keep.or_else(|| self.bible_books.first().cloned());
                self.select_bible_chapter(1);
            }
            None => {
                self.bible_books.clear();
                self.bible_book = None;
                self.bible_chapters.clear();
                self.bible_chapter = None;
            }
        }
    }

    /// Shows every verse of one chapter.
    fn open_bible_chapter(&mut self, book: &str, chapter: i32) {
        let last = match self.data.bibles.get(self.bible_index) {
            Some(bible) => bible
                .verses
                .iter()
                .filter(|verse| verse.book.eq_ignore_ascii_case(book) && verse.chapter == chapter)
                .map(|verse| verse.verse)
                .max()
                .unwrap_or(1),
            None => return,
        };
        let range = if last > 1 {
            format!("1-{last}")
        } else {
            "1".to_string()
        };
        self.bible_reference = format!("{book} {chapter}:{range}");
        self.go_to_bible_reference();
    }

    fn switch_workspace(&mut self, workspace: Workspace) {
        if self.workspace == Workspace::Bible && workspace == Workspace::Songs {
            self.commit_editing();
        }
        self.workspace = workspace;
        if self.active_tab == RibbonTab::Help {
            self.active_tab = RibbonTab::Text;
        }
        self.selected_slide = 0;
        self.selected_range = None;
        if workspace == Workspace::Bible && self.bible_matches.is_empty() {
            self.go_to_bible_reference();
        } else {
            self.transition_started = Instant::now();
        }
        self.status_message = match workspace {
            Workspace::Songs => "Song library".into(),
            Workspace::Bible => "Bible".into(),
        };
    }

    // ------------------------------------------------------------------
    // Clipboard helpers (lyrics editor)
    // ------------------------------------------------------------------

    fn selected_byte_range(&self) -> Option<Range<usize>> {
        let chars = self.selected_range.clone()?;
        if chars.is_empty() {
            return None;
        }
        Some(char_range_to_byte_range(&self.editing.lyrics, &chars))
    }

    fn copy_lyrics(&mut self, ctx: &egui::Context) {
        let Some(range) = self.selected_byte_range() else {
            self.status_message = "Select lyrics to copy.".into();
            return;
        };
        let text = self.editing.lyrics[range].to_string();
        self.app_clipboard = text.clone();
        ctx.copy_text(text);
        self.status_message = "Copied selection.".into();
    }

    fn cut_lyrics(&mut self, ctx: &egui::Context) {
        let Some(range) = self.selected_byte_range() else {
            self.status_message = "Select lyrics to cut.".into();
            return;
        };
        let text = self.editing.lyrics[range.clone()].to_string();
        self.app_clipboard = text.clone();
        ctx.copy_text(text);
        let start_char = self
            .selected_range
            .as_ref()
            .map(|range| range.start)
            .unwrap_or(0);
        self.editing.lyrics.replace_range(range, "");
        self.selected_range = None;
        self.pending_cursor = Some(start_char);
        self.dirty = true;
        self.rebuild_deck();
        self.status_message = "Cut selection.".into();
    }

    fn paste_lyrics(&mut self) {
        if self.app_clipboard.is_empty() {
            self.status_message = "Nothing to paste. Copy text first.".into();
            return;
        }
        let lyric_len = self.editing.lyrics.chars().count();
        let (byte_range, insert_char) = if let Some(chars) = self.selected_range.clone() {
            let start_char = chars.start.min(lyric_len);
            let chars = start_char..chars.end.min(lyric_len);
            (
                char_range_to_byte_range(&self.editing.lyrics, &chars),
                start_char,
            )
        } else {
            (
                self.editing.lyrics.len()..self.editing.lyrics.len(),
                lyric_len,
            )
        };
        let inserted_chars = self.app_clipboard.chars().count();
        self.editing
            .lyrics
            .replace_range(byte_range, &self.app_clipboard);
        self.selected_range = None;
        self.pending_cursor = Some(insert_char + inserted_chars);
        self.dirty = true;
        self.rebuild_deck();
        self.status_message = "Pasted text.".into();
    }

    // ------------------------------------------------------------------
    // Header and ribbon
    // ------------------------------------------------------------------

    /// Title bar: app name, stage keys and the window buttons in one row.
    fn show_header(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let maximized = ui
            .input(|input| input.viewport().maximized)
            .unwrap_or(false);
        // Register the drag area first so the buttons drawn later keep the pointer.
        let drag = ui.interact(
            ui.max_rect(),
            ui.scope_id().with("title_bar_drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.add_space(14.0);
            if let Some(logo) = &self.header_logo {
                let [width, height] = logo.resolution();
                let ratio = width as f32 / height.max(1) as f32;
                let size = vec2((28.0 * ratio).min(64.0), (64.0 / ratio).min(28.0));
                ui.add(egui::Image::new((logo.id(), size)).fit_to_exact_size(size));
            }
            ui.label(
                RichText::new("MPH media display")
                    .font(theme::bold(17.0))
                    .color(Color32::WHITE),
            );
            let subtitle = if self.loading_rx.is_some() {
                "Loading library...".to_string()
            } else {
                format!(
                    "Sunday service · {} song{}{}",
                    self.data.songs.len(),
                    if self.data.songs.len() == 1 { "" } else { "s" },
                    if self.dirty { " · Unsaved" } else { "" }
                )
            };
            ui.label(
                RichText::new(subtitle)
                    .font(theme::proportional(11.5))
                    .color(theme::HEADER_SUBTEXT),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if ribbon_ui::header_button(
                    ui,
                    if self.ribbon_collapsed {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronUp
                    },
                    if self.ribbon_collapsed {
                        "Expand ribbon"
                    } else {
                        "Collapse ribbon"
                    },
                    false,
                    self.ribbon_collapsed,
                    "Collapse or expand the ribbon (Ctrl+F1)",
                ) {
                    self.ribbon_collapsed = !self.ribbon_collapsed;
                }
                ui.add_space(4.0);
                if ribbon_ui::window_button(ui, ribbon_ui::WindowControl::Close) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                let maximize_control = if maximized {
                    ribbon_ui::WindowControl::Restore
                } else {
                    ribbon_ui::WindowControl::Maximize
                };
                if ribbon_ui::window_button(ui, maximize_control) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                if ribbon_ui::window_button(ui, ribbon_ui::WindowControl::Minimize) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                ui.add_space(8.0);
                if ribbon_ui::header_button(
                    ui,
                    Icon::Screen,
                    if self.projector_on {
                        "Close projector  F5"
                    } else {
                        "Open projector  F5"
                    },
                    true,
                    self.projector_on,
                    "Open or close the projector window (F5)",
                ) {
                    self.toggle_projector();
                }
                if ribbon_ui::header_button(
                    ui,
                    Icon::Logo,
                    "Logo  F4",
                    false,
                    self.stage_mode == StageMode::Logo,
                    "Show the church logo (F4)",
                ) {
                    self.toggle_stage(StageMode::Logo);
                }
                if ribbon_ui::header_button(
                    ui,
                    Icon::HideText,
                    "Hide text  F3",
                    false,
                    self.data.background_preferences.hide_text,
                    "Hide or show the slide text (F3)",
                ) {
                    let hidden = self.toggle_hide_text();
                    self.set_status(if hidden {
                        "Hide text: on"
                    } else {
                        "Hide text: off"
                    });
                }
                ui.add_space(4.0);
                if ribbon_ui::header_button(
                    ui,
                    Icon::Black,
                    "Black  F2",
                    false,
                    self.stage_mode == StageMode::Black,
                    "Send a black screen (F2)",
                ) {
                    self.toggle_stage(StageMode::Black);
                }
            });
        });
    }

    fn set_tab(&mut self, tab: RibbonTab) {
        if self.active_tab == tab {
            return;
        }
        self.active_tab = tab;
        if tab != RibbonTab::Help
            && self.workspace == Workspace::Bible
            && self.bible_matches.is_empty()
        {
            self.go_to_bible_reference();
        }
        self.status_message = match tab {
            RibbonTab::Text => "Text ribbon".into(),
            RibbonTab::Background => "Background ribbon".into(),
            RibbonTab::Help => "Help".into(),
        };
    }

    fn show_ribbon(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let tab_row = ui.allocate_ui_with_layout(
            vec2(width, theme::TAB_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.add_space(10.0);
                for tab in RibbonTab::ALL {
                    if ribbon_ui::tab_button(ui, tab.title(), self.active_tab == tab) {
                        self.set_tab(tab);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    let help = self.active_tab == RibbonTab::Help;
                    if ribbon_ui::pill_button(
                        ui,
                        "Bible",
                        self.workspace == Workspace::Bible && !help,
                    ) {
                        self.switch_workspace(Workspace::Bible);
                    }
                    if ribbon_ui::pill_button(
                        ui,
                        "Song library",
                        self.workspace == Workspace::Songs && !help,
                    ) {
                        self.switch_workspace(Workspace::Songs);
                    }
                });
            },
        );
        let tab_rect = tab_row.response.rect;
        ui.painter().line_segment(
            [pos2(0.0, tab_rect.max.y), pos2(width, tab_rect.max.y)],
            Stroke::new(1.0, theme::BORDER_SUBTLE),
        );

        let widths = group_widths(self.active_tab);
        let group_height = if self.active_tab == RibbonTab::Background {
            154.0
        } else {
            GROUP_HEIGHT
        };
        let layout = layout_ribbon_groups(widths, width - 24.0, group_height);
        let (content_rect, _) =
            ui.allocate_exact_size(vec2(width, layout.height + 8.0), Sense::hover());

        for placement in &layout.placements {
            let group_rect = Rect::from_min_size(
                pos2(
                    content_rect.min.x + 12.0 + placement.x,
                    content_rect.min.y + 4.0 + placement.y,
                ),
                vec2(placement.width, group_height),
            );
            let body_rect = Rect::from_min_size(
                group_rect.min,
                vec2(
                    group_rect.width(),
                    group_height - theme::CAPTION_HEIGHT - 4.0,
                ),
            )
            .shrink2(vec2(GROUP_PAD_X, 0.0));

            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(body_rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(body_rect.expand(2.0));
                    ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                    self.ribbon_group_body(ui, placement.index);
                },
            );
            if let Some(caption) = ribbon_caption(self.active_tab, placement.index) {
                group_caption(ui, group_rect, caption);
            }
            if has_separator(&layout, placement) {
                group_separator(ui, group_rect);
            }
        }
        ui.painter().line_segment(
            [
                pos2(0.0, content_rect.max.y),
                pos2(width, content_rect.max.y),
            ],
            Stroke::new(1.0, theme::BORDER),
        );
    }

    fn ribbon_group_body(&mut self, ui: &mut Ui, index: usize) {
        match self.active_tab {
            RibbonTab::Text => match index {
                0 => self.text_group_clipboard(ui),
                1 => self.text_group_layout(ui),
                2 => self.text_group_font(ui),
                3 => self.text_group_paragraph(ui),
                4 => self.text_group_colors(ui),
                5 => self.text_group_animation(ui),
                6 => self.text_group_sync(ui),
                _ => {}
            },
            RibbonTab::Background => match index {
                0 => self.background_group_colour(ui),
                1 => self.background_group_media(ui, false),
                2 => self.background_group_media(ui, true),
                3 => self.background_group_brightness(ui),
                4 => self.background_group_aspect(ui),
                _ => {}
            },
            RibbonTab::Help => match index {
                0 => self.help_group_start(ui),
                1 => self.help_group_keys(ui),
                2 => self.help_group_library(ui),
                3 => self.help_group_backup(ui),
                4 => self.help_group_sync(ui),
                _ => {}
            },
        }
    }

    fn text_group_clipboard(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            if ribbon_ui::large_button(
                ui,
                Icon::Paste,
                "Paste",
                52.0,
                "Paste copied lyrics",
                false,
                false,
            ) {
                self.paste_lyrics();
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                if ribbon_ui::compact_button(
                    ui,
                    Icon::Cut,
                    "Cut",
                    58.0,
                    "Cut selected lyrics",
                    false,
                ) {
                    let ctx = ui.ctx().clone();
                    self.cut_lyrics(&ctx);
                }
                if ribbon_ui::compact_button(
                    ui,
                    Icon::Copy,
                    "Copy",
                    58.0,
                    "Copy selected lyrics",
                    false,
                ) {
                    let ctx = ui.ctx().clone();
                    self.copy_lyrics(&ctx);
                }
            });
        });
    }

    fn text_group_layout(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Manual lines")
                    .size(12.0)
                    .color(theme::RIBBON_INK),
            );
            let mut value = self.max_lines as i32;
            let response = ui
                .add_enabled_ui(!self.data.background_preferences.auto_fit, |ui| {
                    ui.add_sized(
                        vec2(46.0, 26.0),
                        egui::DragValue::new(&mut value).range(1..=12).speed(0.1),
                    )
                })
                .inner
                .on_hover_text("Maximum lines per page when Fit lyrics to screen is off");
            if response.changed() {
                self.max_lines = value.clamp(1, 12) as usize;
                self.rebuild_deck();
                self.transition_started = Instant::now();
            }
        });
        ui.horizontal(|ui| {
            let mut auto_fit = self.data.background_preferences.auto_fit;
            let response = ui.checkbox(
                &mut auto_fit,
                RichText::new("Fit lyrics to screen").size(12.0),
            );
            if response.changed() {
                self.data.background_preferences.auto_fit = auto_fit;
                self.dirty = true;
                self.rebuild_deck();
                self.transition_started = Instant::now();
            }
        });
    }

    fn text_group_font(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            let current_family = self.format.font_family.clone();
            let mut chosen_family = current_family.clone();
            egui::ComboBox::from_id_salt("ribbon_font_family")
                .width(124.0)
                .selected_text(RichText::new(shorten(&current_family, 16)).size(12.0))
                .show_ui(ui, |ui| {
                    for &family in FONT_FAMILIES {
                        ui.selectable_value(&mut chosen_family, family.to_string(), family);
                    }
                });
            if chosen_family != current_family {
                self.format.font_family = chosen_family;
                self.rebuild_deck();
                self.transition_started = Instant::now();
            }

            let current_size = self.format.font_size.round() as i32;
            let mut chosen_size = current_size;
            egui::ComboBox::from_id_salt("ribbon_font_size")
                .width(44.0)
                .selected_text(RichText::new(current_size.to_string()).size(12.0))
                .show_ui(ui, |ui| {
                    for &size in FONT_SIZES {
                        ui.selectable_value(&mut chosen_size, size, size.to_string());
                    }
                });
            if chosen_size != current_size {
                self.format.font_size = chosen_size as f32;
                self.rebuild_deck();
                self.transition_started = Instant::now();
            }

            if ribbon_ui::icon_button(ui, Icon::FontUp, "Increase font size", false, 26.0) {
                self.step_font_size(1);
            }
            if ribbon_ui::icon_button(ui, Icon::FontDown, "Decrease font size", false, 26.0) {
                self.step_font_size(-1);
            }
        });

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            if ribbon_ui::text_toggle(ui, "B", "Bold", self.format.bold, 25.0, 26.0) {
                self.format.bold = !self.format.bold;
                self.transition_started = Instant::now();
            }
            if ribbon_ui::text_toggle(ui, "I", "Italic", self.format.italic, 25.0, 26.0) {
                self.format.italic = !self.format.italic;
                self.transition_started = Instant::now();
            }
            if ribbon_ui::text_toggle(ui, "U", "Underline", self.format.underline, 25.0, 26.0) {
                self.format.underline = !self.format.underline;
                self.transition_started = Instant::now();
            }
            if ribbon_ui::icon_button(ui, Icon::Shadow, "Text shadow", self.format.shadow, 26.0) {
                self.format.shadow = !self.format.shadow;
                self.transition_started = Instant::now();
            }
            let response = ui.color_edit_button_srgba(&mut self.format.text_color);
            let changed = response.changed();
            let color_rect = response.rect;
            response.on_hover_text("Choose font colour");
            if changed {
                self.transition_started = Instant::now();
            }
            if ui.is_rect_visible(color_rect) {
                let color = self.format.text_color;
                ui.painter().rect_stroke(
                    color_rect,
                    CornerRadius::same(4),
                    Stroke::new(1.0, theme::BORDER),
                    StrokeKind::Inside,
                );
                let ink = if color.r() as u32 + color.g() as u32 + color.b() as u32 > 420 {
                    theme::TEXT_PRIMARY
                } else {
                    Color32::WHITE
                };
                ui.painter().text(
                    color_rect.center(),
                    Align2::CENTER_CENTER,
                    "A",
                    theme::bold(14.0),
                    ink,
                );
            }
            if ribbon_ui::compact_button_styled(
                ui,
                Some(Icon::Clear),
                "Clear",
                47.0,
                26.0,
                "Clear text formatting",
                false,
                false,
            ) {
                self.format.bold = false;
                self.format.italic = false;
                self.format.underline = false;
                self.format.shadow = false;
                self.format.text_color = Color32::WHITE;
                self.format.alignment = "Centre".into();
                self.format.line_spacing = 1.0;
                self.format.font_size = 56.0;
                self.rebuild_deck();
                self.transition_started = Instant::now();
            }
        });
    }

    fn step_font_size(&mut self, delta: i32) {
        let current = self.format.font_size.round() as i32;
        let index = FONT_SIZES
            .iter()
            .position(|&size| size == current)
            .unwrap_or(0);
        let next = (index as i32 + delta).clamp(0, FONT_SIZES.len() as i32 - 1) as usize;
        self.format.font_size = FONT_SIZES[next] as f32;
        self.rebuild_deck();
        self.transition_started = Instant::now();
    }

    fn text_group_paragraph(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            for (icon, alignment, tip) in [
                (Icon::AlignLeft, "Left", "Align left"),
                (Icon::AlignCenter, "Centre", "Align centre"),
                (Icon::AlignRight, "Right", "Align right"),
                (Icon::AlignJustify, "Justify", "Justify"),
            ] {
                let selected = self.format.alignment == alignment
                    || (alignment == "Centre"
                        && !matches!(self.format.alignment.as_str(), "Left" | "Right" | "Justify"));
                if ribbon_ui::icon_button(ui, icon, tip, selected, 29.0) {
                    self.format.alignment = alignment.to_string();
                    self.transition_started = Instant::now();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Spacing").size(12.0).color(theme::RIBBON_INK));
            let current_label = LINE_SPACINGS
                .iter()
                .find(|(_, value)| (value - self.format.line_spacing).abs() < 0.001)
                .map(|(label, _)| label.to_string())
                .unwrap_or_else(|| format!("{:.2}", self.format.line_spacing));
            let mut chosen = current_label.clone();
            egui::ComboBox::from_id_salt("ribbon_line_spacing")
                .width(62.0)
                .selected_text(RichText::new(&current_label).size(12.0))
                .show_ui(ui, |ui| {
                    for &(label, _) in LINE_SPACINGS {
                        ui.selectable_value(&mut chosen, label.to_string(), label);
                    }
                });
            if chosen != current_label {
                if let Some((_, value)) = LINE_SPACINGS.iter().find(|(label, _)| *label == chosen) {
                    self.format.line_spacing = *value;
                    self.transition_started = Instant::now();
                }
            }
        });
    }

    fn text_group_colors(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            for color in TEXT_COLOR_PRESETS {
                let selected = self.format.text_color == color;
                let label = format!("Use {} text", color_label(color));
                if ribbon_ui::swatch_button(ui, color, selected, &label, true) {
                    self.format.text_color = color;
                    self.transition_started = Instant::now();
                }
            }
        });
    }

    fn text_group_animation(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
        let current = self.data.background_preferences.slide_transition.clone();
        let current_label = transition_display(&current);
        let mut chosen = current.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("ribbon_transition")
                .width(138.0)
                .selected_text(RichText::new(shorten(&current_label, 20)).size(12.0))
                .show_ui(ui, |ui| {
                    for &(_, value) in TRANSITION_CHOICES {
                        let label = transition_display(value);
                        ui.selectable_value(&mut chosen, value.to_string(), label);
                    }
                });
        });
        if chosen != current {
            self.data.background_preferences.slide_transition = chosen;
            self.dirty = true;
            self.transition_started = Instant::now();
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Duration")
                    .size(12.0)
                    .color(theme::RIBBON_INK),
            );
            let mut duration = self.data.background_preferences.transition_duration_ms;
            let response = ui.add_sized(
                vec2(78.0, 26.0),
                egui::DragValue::new(&mut duration)
                    .range(100..=2000)
                    .speed(10.0)
                    .suffix(" ms"),
            );
            if response.changed() {
                self.data.background_preferences.transition_duration_ms = duration.clamp(100, 2000);
                self.dirty = true;
                self.transition_started = Instant::now();
            }
        });
    }

    fn text_group_sync(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            if ribbon_ui::large_button(
                ui,
                Icon::Cloud,
                "Sync now",
                64.0,
                "Synchronise songs with the cloud",
                false,
                false,
            ) {
                self.start_sync();
            }
            if ribbon_ui::large_button(
                ui,
                Icon::Pair,
                "Pair",
                62.0,
                "Pair or unpair this desktop",
                false,
                false,
            ) {
                self.open_pair_dialog();
            }
        });
    }

    fn background_group_colour(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
        let current = argb_to_color(self.data.background_preferences.background_color_argb);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
            for color in BG_PRESETS.into_iter().take(4) {
                if ribbon_ui::swatch_button(
                    ui,
                    color,
                    current == color
                        && self
                            .data
                            .background_preferences
                            .selected_background_id
                            .is_none(),
                    &format!("Use {} background", color_label(color)),
                    false,
                ) {
                    self.set_background_color(color);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
            for color in BG_PRESETS.into_iter().skip(4) {
                if ribbon_ui::swatch_button(
                    ui,
                    color,
                    current == color
                        && self
                            .data
                            .background_preferences
                            .selected_background_id
                            .is_none(),
                    &format!("Use {} background", color_label(color)),
                    false,
                ) {
                    self.set_background_color(color);
                }
            }
            let mut custom = current;
            let response = ui.color_edit_button_srgba(&mut custom);
            if response.on_hover_text("More background colours").changed() {
                self.set_background_color(custom);
            }
        });
    }

    fn set_background_color(&mut self, color: Color32) {
        self.data.background_preferences.background_color_argb = color_to_argb(color);
        self.data.background_preferences.selected_background_id = None;
        self.background_texture = None;
        self.loaded_background_id = None;
        self.video_player = None;
        self.video_path = None;
        self.video_error = None;
        self.dirty = true;
        self.stage_mode = StageMode::Slide;
        self.transition_started = Instant::now();
    }

    fn background_group_media(&mut self, ui: &mut Ui, video: bool) {
        let kind = if video { "Video" } else { "Image" };
        let query = if video {
            self.video_search.trim().to_lowercase()
        } else {
            self.image_search.trim().to_lowercase()
        };
        let total = self
            .data
            .backgrounds
            .iter()
            .filter(|asset| asset.kind.eq_ignore_ascii_case(kind))
            .count();
        let assets: Vec<BackgroundAsset> = self
            .data
            .backgrounds
            .iter()
            .filter(|asset| {
                asset.kind.eq_ignore_ascii_case(kind)
                    && (query.is_empty()
                        || asset.name.to_lowercase().contains(&query)
                        || asset.file_path.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        let searching = !query.is_empty();
        let search_width = (ui.available_width() - if searching { 66.0 } else { 38.0 }).max(64.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 0.0);
            let search = if video {
                &mut self.video_search
            } else {
                &mut self.image_search
            };
            ui.add(
                egui::TextEdit::singleline(search)
                    .hint_text(format!("Search {}s", kind.to_lowercase()))
                    .desired_width(search_width),
            );
            let count = if searching {
                format!("{}/{}", assets.len(), total)
            } else {
                assets.len().to_string()
            };
            ui.label(RichText::new(count).size(10.0).color(theme::TEXT_TERTIARY));
            if searching && ui.small_button("×").on_hover_text("Clear search").clicked() {
                *search = String::new();
            }
        });
        let selected_id = self
            .data
            .background_preferences
            .selected_background_id
            .clone();
        self.thumbnails.poll(ui.ctx());
        let mut chosen = None;
        let columns = ((ui.available_width() + 3.0) / 35.0).floor().max(1.0) as usize;
        egui::ScrollArea::vertical()
            .id_salt(if video {
                "video_gallery"
            } else {
                "image_gallery"
            })
            .max_height(42.0)
            .min_scrolled_height(42.0)
            .content_margin(egui::Margin::ZERO)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                if assets.is_empty() {
                    if searching {
                        ui.label(
                            RichText::new("No results found")
                                .size(11.5)
                                .color(theme::WARNING),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("No {} files", kind.to_lowercase())).size(11.0),
                        );
                    }
                }
                for row in assets.chunks(columns) {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 18.0),
                        Layout::left_to_right(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                            for asset in row {
                                let selected = selected_id.as_ref() == Some(&asset.id);
                                if media_tile(
                                    ui,
                                    &mut self.thumbnails,
                                    asset,
                                    video,
                                    selected,
                                    vec2(32.0, 18.0),
                                ) {
                                    chosen = Some(asset.id.clone());
                                }
                            }
                        },
                    );
                }
            });
        self.thumbnails.poll(ui.ctx());
        if let Some(id) = chosen {
            self.select_background_asset(id, ui.ctx());
        }
        let mut popup_choice = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 0.0);
            ui.push_id(kind, |ui| {
                ui.menu_button("▾", |ui| {
                    ui.set_width(290.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("All {}s", kind)).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(if searching {
                                    format!("{}/{}", assets.len(), total)
                                } else {
                                    total.to_string()
                                })
                                .size(10.5)
                                .color(theme::TEXT_TERTIARY),
                            );
                        });
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .button("Open folder")
                            .on_hover_text(format!(
                                "Open the folder where {} files are stored",
                                kind.to_lowercase()
                            ))
                            .clicked()
                        {
                            self.open_media_folder(video);
                            ui.close();
                        }
                        if self
                            .data
                            .background_preferences
                            .selected_background_id
                            .is_some()
                            && ui.button("Reset position and size").clicked()
                        {
                            self.reset_selected_media_transform();
                            ui.close();
                        }
                    });
                    ScrollArea::vertical()
                        .id_salt("all_media")
                        .max_height(280.0)
                        .show(ui, |ui| {
                            if assets.is_empty() {
                                if searching {
                                    ui.label(
                                        RichText::new("No results found").color(theme::WARNING),
                                    );
                                } else {
                                    ui.label("No media files");
                                }
                            }
                            for row in assets.chunks(4) {
                                ui.horizontal(|ui| {
                                    for asset in row {
                                        if media_tile(
                                            ui,
                                            &mut self.thumbnails,
                                            asset,
                                            video,
                                            selected_id.as_ref() == Some(&asset.id),
                                            vec2(64.0, 36.0),
                                        ) {
                                            popup_choice = Some(asset.id.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                })
                .response
                .on_hover_text(format!("Show all {} files", kind.to_lowercase()));
            });
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Clear",
                42.0,
                20.0,
                "Clear the selected background",
                false,
                false,
            ) && self
                .data
                .background_preferences
                .selected_background_id
                .is_some()
            {
                self.data.background_preferences.selected_background_id = None;
                self.background_texture = None;
                self.loaded_background_id = None;
                self.video_player = None;
                self.video_path = None;
                self.video_error = None;
                self.dirty = true;
                self.transition_started = Instant::now();
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Import",
                50.0,
                20.0,
                if video {
                    "Import video files"
                } else {
                    "Import image files"
                },
                false,
                false,
            ) {
                let ctx = ui.ctx().clone();
                self.import_background_dialog(kind, &ctx);
            }
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Delete",
                46.0,
                20.0,
                "Delete the selected background",
                false,
                false,
            ) {
                let ctx = ui.ctx().clone();
                self.delete_selected_background(kind, &ctx);
            }
        });
        self.thumbnails.poll(ui.ctx());
        if let Some(id) = popup_choice {
            self.select_background_asset(id, ui.ctx());
        }
        if video {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                let paused = self
                    .video_player
                    .as_ref()
                    .is_some_and(|player| player.is_paused());
                let has_player = self.video_player.is_some();
                let pause_label = if paused { "Play" } else { "Pause" };
                if ui
                    .add_enabled(
                        has_player,
                        egui::Button::new(RichText::new(pause_label).size(11.5))
                            .min_size(vec2(54.0, 20.0)),
                    )
                    .on_hover_text("Pause or continue the video")
                    .clicked()
                {
                    if let Some(player) = &self.video_player {
                        player.toggle_pause();
                    }
                }
                if ui
                    .add_enabled(
                        has_player,
                        egui::Button::new(RichText::new("Restart").size(11.5))
                            .min_size(vec2(56.0, 20.0)),
                    )
                    .on_hover_text("Play the video from the start")
                    .clicked()
                {
                    if let Some(player) = &self.video_player {
                        player.restart();
                    }
                }
                let mut loop_video = self.data.background_preferences.video_loop;
                if ui
                    .checkbox(&mut loop_video, RichText::new("Loop").size(11.5))
                    .changed()
                {
                    self.data.background_preferences.video_loop = loop_video;
                    self.dirty = true;
                    if let Some(player) = &self.video_player {
                        player.set_loop(loop_video);
                    }
                }
            });
        }
    }

    fn open_media_folder(&mut self, video: bool) {
        let dir = self
            .store
            .paths
            .background_folder(if video { "Video" } else { "Image" });
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.notice = Some(("Could not open media folder".into(), error.to_string()));
            return;
        }
        if let Err(error) = std::process::Command::new("explorer").arg(&dir).spawn() {
            self.notice = Some(("Could not open media folder".into(), error.to_string()));
        }
    }

    fn select_background_asset(&mut self, id: String, ctx: &egui::Context) {
        self.data.background_preferences.selected_background_id = Some(id);
        self.dirty = true;
        self.stage_mode = StageMode::Slide;
        self.load_background_texture(ctx);
        self.transition_started = Instant::now();
    }

    fn background_group_brightness(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        let current = self.data.background_preferences.brightness.clamp(0, 100);
        let mut brightness = current;
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 252.0;
            let response = ui.add(
                egui::Slider::new(&mut brightness, 0..=100)
                    .show_value(false)
                    .trailing_fill(true),
            );
            if response.changed() {
                self.data.background_preferences.brightness = brightness;
                self.dirty = true;
                self.transition_started = Instant::now();
            }
        });
        ui.horizontal(|ui| {
            if ribbon_ui::compact_button_styled(
                ui,
                None,
                "Reset",
                54.0,
                25.0,
                "Reset brightness to normal (50)",
                false,
                false,
            ) {
                self.data.background_preferences.brightness = 50;
                self.dirty = true;
                self.transition_started = Instant::now();
            }
            ui.label(
                RichText::new(format!(
                    "{}%",
                    self.data.background_preferences.brightness.clamp(0, 100)
                ))
                .size(11.0)
                .color(theme::TEXT_SECONDARY),
            );
        });
    }

    fn background_group_aspect(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
            let current = self.data.background_preferences.aspect_ratio.clone();
            for &ratio in ASPECT_RATIOS {
                let width = (ratio.chars().count() as f32 * 6.4 + 16.0).max(36.0);
                if ribbon_ui::text_toggle(
                    ui,
                    ratio,
                    &format!("Aspect ratio {ratio}"),
                    current.eq_ignore_ascii_case(ratio),
                    width,
                    28.0,
                ) {
                    self.apply_aspect_ratio(ratio.to_string());
                }
            }
            let is_custom = !ASPECT_RATIOS
                .iter()
                .any(|ratio| current.eq_ignore_ascii_case(ratio));
            if ribbon_ui::text_toggle(
                ui,
                "Custom",
                "Set a custom width:height ratio",
                is_custom,
                58.0,
                28.0,
            ) {
                self.aspect_ratio_input = if is_custom { current } else { "5:4".into() };
                self.aspect_ratio_dialog_open = true;
            }
        });
    }

    fn apply_aspect_ratio(&mut self, ratio: String) -> bool {
        if parse_aspect_ratio(&ratio).is_none() && !ratio.eq_ignore_ascii_case("Current") {
            self.notice = Some((
                "Invalid aspect ratio".into(),
                "Enter a positive width and height, for example 5:4.".into(),
            ));
            return false;
        }
        let previous = self.data.background_preferences.aspect_ratio.clone();
        self.data.background_preferences.aspect_ratio = ratio;
        match self.store.save(&self.data) {
            Ok(()) => {
                self.dirty = true;
                self.transition_started = Instant::now();
                true
            }
            Err(error) => {
                self.data.background_preferences.aspect_ratio = previous;
                self.notice = Some(("Aspect ratio not saved".into(), error.to_string()));
                false
            }
        }
    }

    fn show_aspect_ratio_dialog(&mut self, ctx: &egui::Context) {
        if !self.aspect_ratio_dialog_open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Custom aspect ratio")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Enter the screen width and height, separated by a colon.");
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.aspect_ratio_input)
                        .hint_text("Example: 5:4")
                        .desired_width(180.0),
                );
                let valid = parse_aspect_ratio(self.aspect_ratio_input.trim()).is_some();
                if !valid && !self.aspect_ratio_input.is_empty() {
                    ui.label(
                        RichText::new("Use two positive numbers, such as 5:4.")
                            .size(11.0)
                            .color(theme::WARNING),
                    );
                }
                if response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    && valid
                {
                    apply = true;
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(valid, egui::Button::new("Apply")).clicked() {
                        apply = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        self.aspect_ratio_dialog_open = open && !cancel;
        if apply && self.apply_aspect_ratio(self.aspect_ratio_input.trim().to_string()) {
            self.aspect_ratio_dialog_open = false;
        }
    }

    fn help_group_start(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new("1. Choose a song or Bible passage.  2. Format it with the Text ribbon.  3. Pick a slide.  4. Press F5 to open the projector.")
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
        );
    }

    fn help_group_keys(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new("Arrows / Page Up / Page Down: slides.  Ctrl+Page Up/Down: verse.  1-9: jump to verse.  F2 black, F3 background, F4 logo, F5 projector, Esc close.")
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
        );
    }

    fn help_group_library(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new("Songs, Bibles, and preferences are saved to library.json. Press Save to write changes.")
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
        );
    }

    fn help_group_backup(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ribbon_ui::compact_button(
                ui,
                Icon::Backup,
                "Export",
                76.0,
                "Export .mphbundle",
                false,
            ) {
                self.export_library_dialog();
            }
            if ribbon_ui::compact_button(
                ui,
                Icon::Backup,
                "Import",
                76.0,
                "Import .mphbundle",
                false,
            ) {
                let ctx = ui.ctx().clone();
                self.import_library_dialog(&ctx);
            }
        });
    }

    fn help_group_sync(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ribbon_ui::compact_button(
                ui,
                Icon::Refresh,
                "Refresh now",
                92.0,
                "Sync with the cloud now",
                false,
            ) {
                self.start_sync();
            }
            if ribbon_ui::compact_button(
                ui,
                Icon::Pair,
                "Pair",
                62.0,
                "Pair or unpair this desktop",
                false,
            ) {
                self.open_pair_dialog();
            }
        });
    }

    // ------------------------------------------------------------------
    // Workspace
    // ------------------------------------------------------------------

    fn show_status(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
            ui.add_space(10.0);
            let white = Color32::from_rgb(236, 242, 255);
            let soft = Color32::from_rgb(198, 211, 238);
            let tab = match self.active_tab {
                RibbonTab::Help => "Help",
                _ => match self.workspace {
                    Workspace::Songs => "Song library",
                    Workspace::Bible => "Bible",
                },
            };
            ui.label(RichText::new(tab).font(theme::bold(11.5)).color(white));
            ui.label(RichText::new("|").color(soft));
            ui.label(
                RichText::new(format!(
                    "Slide {} of {}",
                    if self.deck_len() == 0 {
                        0
                    } else {
                        self.selected_slide + 1
                    },
                    self.deck_len()
                ))
                .size(11.5)
                .color(white),
            );
            ui.label(RichText::new("|").color(soft));
            ui.label(
                RichText::new(format!(
                    "Projector: {}",
                    if self.projector_on { "on" } else { "off" }
                ))
                .size(11.5)
                .color(white),
            );
            ui.label(RichText::new("|").color(soft));
            ui.label(
                RichText::new(format!("Stage: {}", stage_label(self.stage_mode)))
                    .size(11.5)
                    .color(white),
            );
            ui.label(RichText::new("|").color(soft));
            ui.label(
                RichText::new(if self.syncing {
                    "Sync: syncing...".to_string()
                } else {
                    format!("Sync: {}", self.sync_status)
                })
                .size(11.5)
                .color(white),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                let clock = chrono::Local::now().format("%H:%M").to_string();
                ui.label(RichText::new(clock).size(11.5).color(white));
                ui.label(RichText::new("|").color(soft));
                let message = if self.loading_rx.is_some() {
                    "Loading...".to_string()
                } else if !self.status_message.is_empty() {
                    self.status_message.clone()
                } else if self.dirty {
                    "Unsaved changes".to_string()
                } else {
                    "Ready".to_string()
                };
                let color = if self.dirty && self.loading_rx.is_none() {
                    Color32::from_rgb(255, 220, 120)
                } else {
                    soft
                };
                ui.label(RichText::new(shorten(&message, 70)).size(11.0).color(color));
            });
        });
    }

    fn show_workspace(&mut self, ui: &mut Ui) {
        if self.active_tab == RibbonTab::Help {
            self.show_help(ui);
            return;
        }
        if self.loading_rx.is_some() {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(160.0);
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Loading library...")
                            .size(16.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                });
            });
            return;
        }
        if self.workspace == Workspace::Songs {
            egui::Panel::left("library_panel")
                .resizable(true)
                .default_size(268.0)
                .size_range(220.0..=380.0)
                .frame(
                    Frame::new()
                        .fill(theme::APP_BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(10, 10)),
                )
                .show(ui, |ui| self.show_library_panel(ui));
            egui::Panel::right("preview_panel")
                .resizable(true)
                .default_size(404.0)
                .size_range(330.0..=560.0)
                .frame(
                    Frame::new()
                        .fill(theme::APP_BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(10, 10)),
                )
                .show(ui, |ui| self.show_preview_panel(ui));
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(theme::APP_BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(4, 10)),
                )
                .show(ui, |ui| self.show_editor_panel(ui));
        } else {
            // Bible workspace: agenda + Bible browser on the left, full verse
            // text and the live preview (with media controls above it) on the right.
            egui::Panel::left("bible_left_panel")
                .resizable(true)
                .default_size(380.0)
                .size_range(280.0..=560.0)
                .frame(
                    Frame::new()
                        .fill(theme::APP_BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(10, 10)),
                )
                .show(ui, |ui| self.show_bible_panel(ui));
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(theme::APP_BACKGROUND)
                        .inner_margin(egui::Margin::symmetric(4, 10)),
                )
                .show(ui, |ui| self.show_bible_workspace(ui));
        }
    }

    fn show_library_panel(&mut self, ui: &mut Ui) {
        let frame = ribbon_ui::card_frame();
        frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Song library")
                    .font(theme::bold(16.0))
                    .color(theme::TEXT_PRIMARY),
            );
            ui.label(
                RichText::new("Select a song to edit its lyrics")
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            ui.separator();

            let search_response = ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search songs")
                    .desired_width(f32::INFINITY),
            );
            if search_response.changed() {
                self.apply_filter();
            }
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Sort")
                        .size(11.5)
                        .color(theme::TEXT_SECONDARY),
                );
                let current = self.sort_mode;
                let mut chosen = current;
                egui::ComboBox::from_id_salt("library_sort")
                    .width(130.0)
                    .selected_text(RichText::new(current.label()).size(12.0))
                    .show_ui(ui, |ui| {
                        for mode in [SortMode::Alphabetical, SortMode::Recent, SortMode::Oldest] {
                            ui.selectable_value(&mut chosen, mode, mode.label());
                        }
                    });
                if chosen != current {
                    self.sort_mode = chosen;
                    self.apply_filter();
                }
            });
            ui.label(
                RichText::new(format!("{} songs", self.filtered.len()))
                    .size(10.5)
                    .color(theme::TEXT_TERTIARY),
            );
            ui.add_space(2.0);
            ui.separator();

            let mut clicked = None;
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                    for &index in &self.filtered {
                        let song = &self.data.songs[index];
                        let selected = self.selected_song == Some(index);
                        let subtitle = song
                            .subtitle
                            .as_deref()
                            .filter(|value| !value.trim().is_empty())
                            .unwrap_or("No subtitle");
                        if song_row(ui, &song.title, subtitle, selected) {
                            clicked = Some(index);
                        }
                    }
                    if self.filtered.is_empty() {
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(if self.data.songs.is_empty() {
                                    "No songs yet. Click New song."
                                } else {
                                    "No songs match this search."
                                })
                                .size(12.0)
                                .color(theme::TEXT_SECONDARY),
                            );
                        });
                    }
                });
            if let Some(index) = clicked {
                self.select_song(index);
            }
        });
    }

    fn show_editor_panel(&mut self, ui: &mut Ui) {
        ribbon_ui::card_frame().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Song editor")
                            .font(theme::bold(16.0))
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Edit lyrics — slides update as you type")
                            .size(11.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Delete",
                        62.0,
                        28.0,
                        "Delete this song locally and, if linked, from the paired website",
                        false,
                        false,
                    ) {
                        self.delete_current_song();
                    }
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Save",
                        56.0,
                        28.0,
                        "Save the library to disk",
                        true,
                        true,
                    ) {
                        self.save_library();
                    }
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Add to agenda",
                        90.0,
                        28.0,
                        "Add this song to the service agenda",
                        false,
                        false,
                    ) {
                        self.add_current_song_to_agenda();
                    }
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "New song",
                        76.0,
                        28.0,
                        "Start a blank song",
                        false,
                        false,
                    ) {
                        self.new_song();
                    }
                    if self.dirty {
                        ui.label(
                            RichText::new("Unsaved changes")
                                .size(11.0)
                                .color(theme::WARNING),
                        );
                    }
                });
            });
            ui.add_space(8.0);

            ui.label(
                RichText::new("SONG TITLE")
                    .font(theme::bold(10.5))
                    .color(theme::TEXT_SECONDARY),
            );
            let title_changed = ui
                .add(
                    egui::TextEdit::singleline(&mut self.editing.title)
                        .hint_text("Song title")
                        .font(FontId::proportional(18.0))
                        .desired_width(f32::INFINITY),
                )
                .changed();
            if title_changed {
                self.dirty = true;
                if let Some(index) = self.selected_song {
                    if let Some(song) = self.data.songs.get_mut(index) {
                        song.title = self.editing.title.clone();
                    }
                    if let Some(cache) = self.title_cache.get_mut(index) {
                        *cache = self.editing.title.to_lowercase();
                    }
                }
                self.apply_filter();
            }
            ui.add_space(4.0);

            ui.label(
                RichText::new("SUBTITLE (ALTERNATIVE TITLE)")
                    .font(theme::bold(10.5))
                    .color(theme::TEXT_SECONDARY),
            );
            let subtitle_changed = ui
                .add(
                    egui::TextEdit::singleline(
                        self.editing.subtitle.get_or_insert_with(String::new),
                    )
                    .hint_text("Optional alternative title")
                    .desired_width(f32::INFINITY),
                )
                .changed();
            if subtitle_changed {
                self.dirty = true;
            }
            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.label(
                    RichText::new("Language")
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
                let current = self.editing.song_language.clone();
                let mut chosen = current.clone();
                egui::ComboBox::from_id_salt("song_language")
                    .width(92.0)
                    .selected_text(RichText::new(&current).size(12.0))
                    .show_ui(ui, |ui| {
                        for language in ["Telugu", "English", "Hindi", "Other"] {
                            ui.selectable_value(&mut chosen, language.to_string(), language);
                        }
                    });
                if chosen != current {
                    self.editing.song_language = chosen;
                    self.dirty = true;
                }
                let mut choir = self.editing.is_choir_practice;
                if ui
                    .checkbox(&mut choir, RichText::new("Choir practice").size(12.0))
                    .changed()
                {
                    self.editing.is_choir_practice = choir;
                    self.dirty = true;
                }
                let mut christmas = self.editing.is_christmas_song;
                if ui
                    .checkbox(&mut christmas, RichText::new("Christmas").size(12.0))
                    .changed()
                {
                    self.editing.is_christmas_song = christmas;
                    self.dirty = true;
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.label(
                    RichText::new("Tags")
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
                let mut church = true;
                ui.add_enabled(
                    false,
                    egui::Checkbox::new(&mut church, RichText::new("Church").size(12.0)),
                );
                for tag in ["Youth", "SundaySchool"] {
                    let mut on = self.editing.tags.iter().any(|value| value == tag);
                    if ui
                        .checkbox(&mut on, RichText::new(tag).size(12.0))
                        .changed()
                    {
                        if on {
                            if !self.editing.tags.iter().any(|value| value == tag) {
                                self.editing.tags.push(tag.to_string());
                            }
                        } else {
                            self.editing.tags.retain(|value| value != tag);
                        }
                        self.dirty = true;
                    }
                }
            });

            ui.label(
                RichText::new("EDIT HISTORY SOURCE   Window application")
                    .font(theme::bold(9.5))
                    .color(theme::TEXT_TERTIARY),
            );
            ui.add_space(2.0);

            ui.label(
                RichText::new("LYRICS")
                    .font(theme::bold(10.5))
                    .color(theme::TEXT_SECONDARY),
            );
            let editor_id = egui::Id::unique("lyrics_editor");
            let remaining = (ui.available_height() - 30.0).max(180.0);
            let lyrics_width = ui.available_width();
            let output = ScrollArea::vertical()
                .id_salt("song_lyrics_scroll")
                .max_height(remaining)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_sized(
                        vec2(lyrics_width, remaining),
                        egui::TextEdit::multiline(&mut self.editing.lyrics)
                            .id(editor_id)
                            .font(FontId::proportional(14.0))
                            .lock_focus(true)
                            .desired_width(f32::INFINITY)
                            .hint_text("Type or paste lyrics. Leave a blank line between verses."),
                    )
                })
                .inner;
            if output.changed() {
                self.dirty = true;
                self.selected_range = None;
                self.rebuild_deck();
                self.transition_started = Instant::now();
            }

            if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), editor_id) {
                if let Some(range) = state.cursor.char_range() {
                    let sorted = range.as_sorted_char_range();
                    self.selected_range = if sorted.is_empty() {
                        None
                    } else {
                        Some(sorted.start.0..sorted.end.0)
                    };
                } else {
                    self.selected_range = None;
                }
                if let Some(cursor) = self.pending_cursor.take() {
                    use egui::text::{CCursor, CCursorRange};
                    state
                        .cursor
                        .set_char_range(Some(CCursorRange::one(CCursor::new(
                            cursor.min(self.editing.lyrics.chars().count()),
                        ))));
                    state.store(ui.ctx(), editor_id);
                    self.selected_range = None;
                }
            }

            let status = match self.song_deck.verse_index_of(self.selected_slide) {
                Some(verse) => {
                    let start = self
                        .song_deck
                        .verse_slide_indexes
                        .get(verse)
                        .copied()
                        .unwrap_or(0);
                    format!(
                        "Verse {}, page {} of {} · {} slides",
                        verse + 1,
                        self.selected_slide.saturating_sub(start) + 1,
                        self.song_deck.page_count_of(verse),
                        self.song_deck.slides.len()
                    )
                }
                None => format!("{} slides", self.song_deck.slides.len()),
            };
            ui.label(
                RichText::new(status)
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            );
        });
    }

    fn show_bible_panel(&mut self, ui: &mut Ui) {
        ribbon_ui::card_frame().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.set_width(ui.available_width());

            ui.label(
                RichText::new(&self.bible_message)
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
            if self.bible_books.is_empty() {
                self.refresh_bible_books();
            }
            ui.separator();
            egui::CollapsingHeader::new("Service agenda")
                .id_salt("bible_service_agenda")
                .default_open(true)
                .show(ui, |ui| self.show_agenda_section(ui));
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let response = egui::Frame::NONE
                    .stroke(Stroke::new(1.5, theme::TEXT_SECONDARY))
                    .corner_radius(4)
                    .inner_margin(3)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bible_reference)
                                .frame(Frame::NONE)
                                .hint_text("John 3:16 or Psalm 23:1-6")
                                .desired_width(240.0),
                        )
                    })
                    .inner;
                let enter =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if ribbon_ui::compact_button_styled(
                    ui,
                    None,
                    "Go",
                    48.0,
                    28.0,
                    "Go to reference",
                    true,
                    true,
                ) || enter
                {
                    self.go_to_bible_reference();
                }
                let names: Vec<String> = self.data.bibles.iter().map(|b| b.name.clone()).collect();
                ui.label("Translation");
                let current = self.bible_index.min(names.len().saturating_sub(1));
                let mut chosen = current;
                egui::ComboBox::from_id_salt("bible_translation")
                    .width(170.0)
                    .selected_text(names.get(current).map(String::as_str).unwrap_or("No Bible"))
                    .show_ui(ui, |ui| {
                        for (index, name) in names.iter().enumerate() {
                            ui.selectable_value(&mut chosen, index, name);
                        }
                        ui.separator();
                        if ui.button("Add Bible translation...").clicked() {
                            ui.close();
                            self.import_bible_dialog();
                        }
                    });
                if chosen != current && !names.is_empty() {
                    self.bible_index = chosen;
                    self.refresh_bible_books();
                    self.go_to_bible_reference();
                }
            });
            self.show_bible_browser(ui);
        });
    }

    /// Browse books, chapters and verses in adjacent, independently scrollable grids.
    fn show_bible_browser(&mut self, ui: &mut Ui) {
        let books = self.bible_books.clone();
        let chapters = self.bible_chapters.clone();
        let verses = self.bible_verse_numbers.clone();
        let selected_book = self.bible_book.clone();
        let selected_chapter = self.bible_chapter;
        let selected_verse = self
            .bible_matches
            .get(self.selected_slide)
            .filter(|v| {
                Some(v.book.as_str()) == selected_book.as_deref()
                    && Some(v.chapter) == selected_chapter
            })
            .map(|v| v.verse);
        let height = (ui.available_height() - 12.0).clamp(40.0, 420.0);
        let width = ui.available_width();
        let books_width = (width * 0.44).max(90.0);
        let chapter_width = (width * 0.28).max(74.0);
        let verse_width = (width - books_width - chapter_width - 12.0).max(74.0);
        let mut book_clicked = None;
        let mut chapter_clicked = None;
        let mut verse_clicked = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(books_width);
                ui.label(
                    RichText::new("BOOKS")
                        .size(10.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ScrollArea::vertical()
                    .id_salt("book_grid")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let columns = (books_width / 100.0).floor().clamp(1.0, 4.0) as usize;
                        let rows = books.len().div_ceil(columns).max(1);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
                            for (column, chunk) in books.chunks(rows).enumerate() {
                                ui.vertical(|ui| {
                                    ui.set_width((books_width / columns as f32 - 3.0).max(22.0));
                                    for (row, name) in chunk.iter().enumerate() {
                                        let index = column * rows + row;
                                        let color = bible_book_color(index);
                                        let selected = selected_book.as_ref() == Some(name);
                                        let button = egui::Button::new(
                                            RichText::new(name).size(11.0).color(Color32::WHITE),
                                        )
                                        .fill(color)
                                        .stroke(Stroke::new(
                                            if selected { 2.0 } else { 0.0 },
                                            Color32::WHITE,
                                        ))
                                        .min_size(vec2(
                                            (books_width / columns as f32 - 5.0).max(20.0),
                                            20.0,
                                        ))
                                        .truncate();
                                        if ui.add(button).on_hover_text(name).clicked() {
                                            book_clicked = Some(name.clone());
                                        }
                                    }
                                });
                            }
                        });
                    });
            });
            ui.vertical(|ui| {
                ui.set_width(chapter_width);
                ui.label(
                    RichText::new("CHAPTERS")
                        .size(10.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ScrollArea::vertical()
                    .id_salt("chapter_grid")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        number_columns(
                            ui,
                            &chapters,
                            selected_chapter,
                            chapter_width,
                            &mut chapter_clicked,
                        );
                    });
            });
            ui.vertical(|ui| {
                ui.set_width(verse_width);
                ui.label(
                    RichText::new("VERSES")
                        .size(10.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ScrollArea::vertical()
                    .id_salt("verse_grid")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        number_columns(
                            ui,
                            &verses,
                            selected_verse,
                            verse_width,
                            &mut verse_clicked,
                        );
                    });
            });
        });
        if let Some(book) = book_clicked {
            self.bible_book = Some(book.clone());
            self.select_bible_chapter(1);
            if let Some(chapter) = self.bible_chapter {
                self.open_bible_chapter(&book, chapter);
            }
        } else if let Some(chapter) = chapter_clicked {
            if let Some(book) = self.bible_book.clone() {
                self.open_bible_chapter(&book, chapter);
            }
        } else if let Some(verse) = verse_clicked {
            if let Some(book) = self.bible_book.clone() {
                if let Some(chapter) = self.bible_chapter {
                    let matches = |v: &BibleVerse| {
                        v.book.eq_ignore_ascii_case(&book)
                            && v.chapter == chapter
                            && v.verse == verse
                    };
                    let mut index = self.bible_matches.iter().position(matches);
                    if index.is_none() {
                        self.open_bible_chapter(&book, chapter);
                        index = self.bible_matches.iter().position(matches);
                    }
                    if let Some(index) = index {
                        self.set_slide(index);
                    }
                }
            }
        }
    }

    fn show_bible_workspace(&mut self, ui: &mut Ui) {
        let total = ui.available_height();
        let verses_height = (total * 0.52).clamp(180.0, (total - 260.0).max(180.0));
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), verses_height),
            Layout::top_down(Align::Min),
            |ui| self.show_verse_list(ui),
        );
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), ui.available_height()),
            Layout::top_down(Align::Min),
            |ui| self.show_live_card(ui),
        );
    }

    /// Full verse text with click, shift-click and drag multi-selection.
    fn show_verse_list(&mut self, ui: &mut Ui) {
        ribbon_ui::card_frame().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.set_width(ui.available_width());
            let verses = self.bible_matches.clone();
            let selection = self.verse_selection.clone();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&self.bible_message)
                        .font(theme::bold(13.0))
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if selection.as_ref().is_some_and(|r| r.len() > 1) {
                        if ui.small_button("Clear selection").clicked() {
                            self.verse_selection = None;
                            self.verse_select_anchor = None;
                            self.verse_dragging = false;
                        }
                    }
                    if ribbon_ui::compact_button_styled(
                        ui,
                        None,
                        "Add to agenda",
                        96.0,
                        24.0,
                        "Add the selected verse or range to the service agenda",
                        true,
                        false,
                    ) {
                        self.add_selected_verse_to_agenda();
                    }
                });
            });
            ui.separator();
            let pointer_down = ui.input(|input| input.pointer.primary_down());
            let shift = ui.input(|input| input.modifiers.shift);
            if !pointer_down {
                self.verse_dragging = false;
            }
            ScrollArea::vertical()
                .id_salt("bible_verse_text_list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                    if verses.is_empty() {
                        ui.label(
                            RichText::new("Enter a reference on the left, for example Luke 1:1-4.")
                                .size(12.0)
                                .color(theme::TEXT_SECONDARY),
                        );
                    }
                    for (index, verse) in verses.iter().enumerate() {
                        let selected = selection.as_ref().is_some_and(|r| r.contains(&index));
                        let current = index == self.selected_slide;
                        let fill = if selected {
                            theme::ACCENT_LIGHT
                        } else if current {
                            theme::SURFACE_HOVER
                        } else {
                            Color32::TRANSPARENT
                        };
                        let inner = egui::Frame::NONE
                            .fill(fill)
                            .inner_margin(egui::Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                                    ui.label(
                                        RichText::new(verse.verse.to_string())
                                            .size(12.0)
                                            .strong()
                                            .color(if selected || current {
                                                theme::ACCENT_DARK
                                            } else {
                                                theme::TEXT_TERTIARY
                                            }),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&verse.text)
                                                .size(13.0)
                                                .color(theme::TEXT_PRIMARY),
                                        )
                                        .wrap(),
                                    );
                                });
                            })
                            .response;
                        let response = ui.interact(
                            inner.rect,
                            ui.make_persistent_id(("bible_verse_row", index)),
                            Sense::click(),
                        );
                        if response.clicked() {
                            let anchor = self.verse_select_anchor.unwrap_or(index);
                            if shift {
                                let start = anchor.min(index);
                                let end = anchor.max(index) + 1;
                                self.verse_selection = Some(start..end);
                                self.selected_slide = start;
                                self.verse_select_anchor = Some(anchor);
                            } else {
                                self.verse_select_anchor = Some(index);
                                self.verse_selection = Some(index..index + 1);
                                self.selected_slide = index;
                            }
                            self.transition_started = Instant::now();
                        } else if response.drag_started() {
                            self.verse_dragging = true;
                            self.verse_select_anchor = Some(index);
                            self.verse_selection = Some(index..index + 1);
                            self.selected_slide = index;
                        } else if self.verse_dragging && pointer_down && response.hovered() {
                            if let Some(anchor) = self.verse_select_anchor {
                                let start = anchor.min(index);
                                let end = anchor.max(index) + 1;
                                self.verse_selection = Some(start..end);
                                self.selected_slide = start;
                            }
                        }
                    }
                });
        });
    }

    fn show_preview_panel(&mut self, ui: &mut Ui) {
        let total_height = ui.available_height();
        let slides_height = (total_height * 0.40).clamp(150.0, (total_height - 220.0).max(150.0));
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), slides_height),
            Layout::top_down(Align::Min),
            |ui| self.show_slides_card(ui),
        );
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), ui.available_height()),
            Layout::top_down(Align::Min),
            |ui| self.show_live_card(ui),
        );
    }

    fn show_slides_card(&mut self, ui: &mut Ui) {
        ribbon_ui::card_frame().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Slides")
                        .font(theme::bold(14.0))
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} verse{}",
                            self.deck().verse_count(),
                            if self.deck().verse_count() == 1 {
                                ""
                            } else {
                                "s"
                            }
                        ))
                        .size(10.5)
                        .color(theme::TEXT_TERTIARY),
                    );
                });
            });
            ui.add_space(2.0);
            let rows: Vec<(usize, String, String, bool)> = {
                let deck = self.deck();
                let current_verse = deck.verse_index_of(self.selected_slide);
                deck.verse_slide_indexes
                    .iter()
                    .enumerate()
                    .map(|(verse, &index)| {
                        let label = format!("v{}", verse + 1);
                        let text = deck.slides[index].replace("\r\n", " · ");
                        (index, label, text, current_verse == Some(verse))
                    })
                    .collect()
            };
            let mut clicked = None;
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                    for (index, label, text, selected) in rows {
                        if slide_row(ui, &label, &text, selected) {
                            clicked = Some(index);
                        }
                    }
                });
            if let Some(index) = clicked {
                self.set_slide(index);
            }
        });
    }

    fn show_live_card(&mut self, ui: &mut Ui) {
        ribbon_ui::card_frame().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                ui.label(
                    RichText::new("Live slide")
                        .font(theme::bold(14.0))
                        .color(theme::TEXT_PRIMARY),
                );
                let frozen = self.frozen.is_some();
                if ribbon_ui::icon_button(
                    ui,
                    Icon::Freeze,
                    if frozen {
                        "Unfreeze projector (resume live output)"
                    } else {
                        "Freeze projector output while preview continues"
                    },
                    frozen,
                    20.0,
                ) {
                    self.toggle_freeze(ui.ctx());
                }
                if frozen {
                    ui.label(
                        RichText::new("Projector frozen")
                            .size(10.5)
                            .color(theme::WARNING),
                    );
                }
            });
            ui.label(
                RichText::new("What your congregation will see")
                    .size(10.5)
                    .color(theme::TEXT_SECONDARY),
            );
            if self.workspace == Workspace::Bible {
                self.show_media_controls_bar(ui);
            }
            ui.add_space(4.0);

            let button_space = 38.0;
            let canvas_height = (ui.available_height() - button_space).max(120.0);
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), canvas_height), Sense::hover());
            let backdrop = Rect::from_min_size(area.min, area.size());
            ui.painter().rect_filled(
                backdrop,
                CornerRadius::same(4),
                Color32::from_rgb(18, 24, 34),
            );

            let prefs = self.data.background_preferences.clone();
            let ratio = prefs.aspect_ratio.clone();
            let fitted = fit_aspect(
                IRect::new(
                    backdrop.min.x as i32,
                    backdrop.min.y as i32,
                    backdrop.width() as i32,
                    backdrop.height() as i32,
                ),
                &ratio,
            );
            let canvas_rect = Rect::from_min_size(
                pos2(fitted.x as f32, fitted.y as f32),
                vec2(fitted.width as f32, fitted.height as f32),
            );
            let slide_text = self.effective_slide_text();
            let painter = ui.painter_at(backdrop);
            let media_transform = self.selected_media_transform();
            let transitioning = paint_slide_canvas(
                &painter,
                canvas_rect,
                &slide_text,
                &self.format,
                &prefs,
                self.stage_mode,
                self.background_texture.as_ref(),
                self.header_logo.as_ref(),
                media_transform,
                self.transition_started,
            );
            self.interact_with_preview_media(ui, canvas_rect, backdrop);
            if transitioning {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            if self.stage_mode != StageMode::Slide {
                ui.painter().text(
                    pos2(backdrop.min.x + 10.0, backdrop.max.y - 8.0),
                    Align2::LEFT_BOTTOM,
                    stage_label(self.stage_mode),
                    theme::proportional(11.0),
                    Color32::from_white_alpha(190),
                );
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                if ribbon_ui::compact_button_styled(
                    ui,
                    None,
                    "‹ Previous",
                    82.0,
                    30.0,
                    "Previous slide",
                    false,
                    false,
                ) {
                    self.previous_slide();
                }
                let live_label = if self.projector_on {
                    "● Projector on"
                } else {
                    "● Go live"
                };
                if ribbon_ui::compact_button_styled(
                    ui,
                    None,
                    live_label,
                    92.0,
                    30.0,
                    "Open or close the projector (F5)",
                    true,
                    true,
                ) {
                    self.toggle_projector();
                }
                if ribbon_ui::compact_button_styled(
                    ui,
                    None,
                    "Next ›",
                    66.0,
                    30.0,
                    "Next slide",
                    false,
                    false,
                ) {
                    self.next_slide();
                }
                let can_reset = self.has_media_transform_changes();
                if ui
                    .add_enabled(
                        can_reset,
                        egui::Button::new(RichText::new("Reset").size(11.5))
                            .min_size(vec2(58.0, 30.0)),
                    )
                    .on_hover_text(if can_reset {
                        "Reset the selected image or video to its original position and size"
                    } else {
                        "Move or resize the selected image or video to enable Reset"
                    })
                    .clicked()
                {
                    self.reset_selected_media_transform();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let count = self.deck_len();
                    let text = if count == 0 {
                        "0 / 0".to_string()
                    } else {
                        format!("{} / {}", self.selected_slide + 1, count)
                    };
                    ui.label(RichText::new(text).size(11.0).color(theme::TEXT_SECONDARY));
                });
            });
        });
    }

    /// Compact video/media control strip placed above the preview in the Bible workspace.
    fn show_media_controls_bar(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            let has_player = self.video_player.is_some();
            let paused = self
                .video_player
                .as_ref()
                .is_some_and(|player| player.is_paused());
            let label = if paused { "Play" } else { "Pause" };
            if ui
                .add_enabled(
                    has_player,
                    egui::Button::new(RichText::new(label).size(11.0)).min_size(vec2(64.0, 24.0)),
                )
                .on_hover_text("Pause or continue the background video")
                .clicked()
            {
                if let Some(player) = &self.video_player {
                    player.toggle_pause();
                }
            }
            if ui
                .add_enabled(
                    has_player,
                    egui::Button::new(RichText::new("Restart").size(11.0))
                        .min_size(vec2(58.0, 24.0)),
                )
                .on_hover_text("Play the background video from the start")
                .clicked()
            {
                if let Some(player) = &self.video_player {
                    player.restart();
                }
            }
            let mut loop_video = self.data.background_preferences.video_loop;
            if ui
                .checkbox(&mut loop_video, RichText::new("Loop").size(11.0))
                .changed()
            {
                self.data.background_preferences.video_loop = loop_video;
                self.dirty = true;
                if let Some(player) = &self.video_player {
                    player.set_loop(loop_video);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.video_player.is_some() {
                    "Video"
                } else if self.background_texture.is_some() {
                    "Image"
                } else {
                    "No media"
                };
                ui.label(RichText::new(label).size(10.5).color(theme::TEXT_TERTIARY));
            });
        });
        ui.separator();
    }

    fn toggle_freeze(&mut self, _ctx: &egui::Context) {
        if self.frozen.take().is_some() {
            self.status_message = "Freeze: off".into();
            self.transition_started = Instant::now();
            return;
        }
        // Hold the slide, layout, stage and media transform on the projector.
        // A playing video keeps streaming live frames to the projector while
        // frozen; image backgrounds keep their static texture.
        let live_video = self.video_player.is_some();
        self.frozen = Some(FrozenFrame {
            slide_text: self.effective_slide_text(),
            format: self.format.clone(),
            prefs: self.data.background_preferences.clone(),
            stage: self.stage_mode,
            background_texture: self.background_texture.clone(),
            header_logo: self.header_logo.clone(),
            media_transform: self.selected_media_transform(),
            live_video,
            started: Instant::now(),
        });
        self.status_message = if live_video {
            "Freeze: on (projector held, video playing)".into()
        } else {
            "Freeze: on (projector held)".into()
        };
    }

    fn has_media_transform_changes(&self) -> bool {
        let (scale, offset_x, offset_y) = self.selected_media_transform();
        (scale - 1.0).abs() > 0.001 || offset_x.abs() > 0.001 || offset_y.abs() > 0.001
    }

    fn selected_media_transform(&self) -> (f32, f32, f32) {
        self.data
            .background_preferences
            .selected_background_id
            .as_deref()
            .and_then(|id| self.data.backgrounds.iter().find(|asset| asset.id == id))
            .map(|asset| (asset.scale, asset.offset_x, asset.offset_y))
            .unwrap_or((1.0, 0.0, 0.0))
    }

    fn interact_with_preview_media(&mut self, ui: &mut Ui, canvas: Rect, view: Rect) {
        if self.background_texture.is_none()
            || matches!(self.stage_mode, StageMode::Black | StageMode::Logo)
        {
            self.media_drag = None;
            return;
        }
        let Some(texture) = self.background_texture.as_ref() else {
            return;
        };
        let transform = self.selected_media_transform();
        let image_rect = transformed_media_rect(canvas, texture.resolution_vec2(), transform);
        let visible_rect = image_rect.intersect(view);
        if !visible_rect.is_positive() {
            if self.media_drag.take().is_some() {
                self.persist_selected_media_transform();
            }
            return;
        }
        let mut dragging = false;

        let move_response = ui
            .interact(
                visible_rect,
                ui.make_persistent_id("preview_media_move"),
                Sense::drag(),
            )
            .on_hover_text("Drag to move the selected image or video");
        if move_response.drag_started() {
            if let Some(pointer) = move_response.interact_pointer_pos() {
                self.media_drag = Some(MediaDragState {
                    kind: MediaDragKind::Move,
                    start_pointer: pointer,
                    start_scale: transform.0,
                    start_offset_x: transform.1,
                    start_offset_y: transform.2,
                    start_rect: image_rect,
                });
            }
        }
        if move_response.dragged() {
            dragging = true;
            if let (Some(pointer), Some(drag)) =
                (move_response.interact_pointer_pos(), self.media_drag)
            {
                if matches!(drag.kind, MediaDragKind::Move) {
                    self.update_selected_media_transform(
                        drag.start_scale,
                        drag.start_offset_x
                            + (pointer.x - drag.start_pointer.x) / canvas.width().max(1.0),
                        drag.start_offset_y
                            + (pointer.y - drag.start_pointer.y) / canvas.height().max(1.0),
                    );
                }
            }
        }

        let handle_size = 12.0;
        let corners = [
            image_rect.left_top(),
            image_rect.right_top(),
            image_rect.left_bottom(),
            image_rect.right_bottom(),
        ];
        let anchors = [
            image_rect.right_bottom(),
            image_rect.left_bottom(),
            image_rect.right_top(),
            image_rect.left_top(),
        ];
        let painter = ui.painter_at(view);
        painter.with_clip_rect(view).rect_stroke(
            image_rect,
            CornerRadius::ZERO,
            Stroke::new(1.5, Color32::from_rgb(77, 143, 255)),
            StrokeKind::Inside,
        );
        for (index, (corner, anchor)) in corners.into_iter().zip(anchors).enumerate() {
            let handle =
                Rect::from_center_size(corner, vec2(handle_size, handle_size)).intersect(view);
            if !handle.is_positive() {
                continue;
            }
            let response = ui
                .interact(
                    handle,
                    ui.make_persistent_id(("preview_media_resize", index)),
                    Sense::drag(),
                )
                .on_hover_text("Drag a corner to resize while keeping the media proportions");
            painter.rect_filled(handle, CornerRadius::same(2), Color32::WHITE);
            painter.rect_stroke(
                handle,
                CornerRadius::same(2),
                Stroke::new(1.5, Color32::from_rgb(42, 105, 235)),
                StrokeKind::Inside,
            );
            if response.drag_started() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    self.media_drag = Some(MediaDragState {
                        kind: MediaDragKind::Resize,
                        start_pointer: pointer,
                        start_scale: transform.0,
                        start_offset_x: transform.1,
                        start_offset_y: transform.2,
                        start_rect: image_rect,
                    });
                }
            }
            if response.dragged() {
                dragging = true;
                if let (Some(pointer), Some(drag)) =
                    (response.interact_pointer_pos(), self.media_drag)
                {
                    if matches!(drag.kind, MediaDragKind::Resize) {
                        let (scale, offset_x, offset_y) = resize_media_transform(
                            canvas,
                            drag.start_rect,
                            anchor,
                            corner,
                            drag.start_pointer,
                            pointer,
                            drag.start_scale,
                        );
                        self.update_selected_media_transform(scale, offset_x, offset_y);
                    }
                }
            }
        }

        if self.media_drag.is_some() && !dragging {
            self.media_drag = None;
            self.persist_selected_media_transform();
        }
    }

    fn update_selected_media_transform(&mut self, scale: f32, offset_x: f32, offset_y: f32) {
        let Some(selected) = self
            .data
            .background_preferences
            .selected_background_id
            .as_deref()
        else {
            return;
        };
        if let Some(asset) = self
            .data
            .backgrounds
            .iter_mut()
            .find(|asset| asset.id == selected)
        {
            asset.scale = scale.clamp(0.1, 5.0);
            asset.offset_x = offset_x.clamp(-2.0, 2.0);
            asset.offset_y = offset_y.clamp(-2.0, 2.0);
        }
    }

    fn persist_selected_media_transform(&mut self) {
        self.dirty = true;
        if let Err(error) = self.store.save(&self.data) {
            self.notice = Some(("Media transform not saved".into(), error.to_string()));
        }
    }

    fn reset_selected_media_transform(&mut self) {
        if let Some(selected) = self
            .data
            .background_preferences
            .selected_background_id
            .clone()
        {
            if let Some(asset) = self.data.backgrounds.iter_mut().find(|a| a.id == selected) {
                asset.scale = 1.0;
                asset.offset_x = 0.0;
                asset.offset_y = 0.0;
            }
            self.persist_selected_media_transform();
            // Clearing the selection also drops the background texture and
            // video player, so editing the background never leaves a stale
            // frozen preview or a hidden decoder running behind the editor.
            self.data.background_preferences.selected_background_id = None;
            self.background_texture = None;
            self.video_player = None;
            self.video_path = None;
            self.video_error = None;
            self.transition_started = Instant::now();
        }
    }

    fn show_help(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::APP_BACKGROUND)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| {
                ribbon_ui::card_frame().show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("MPH media display help")
                            .font(theme::bold(20.0))
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("A quick guide for service operators")
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(10.0);
                    Frame::new()
                        .fill(theme::ACCENT_LIGHT)
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("All controls are safe to explore until you open the projector. Song edits are saved with Save. Agenda changes save to the agenda file right away. Use Help > Export for a full backup.")
                                    .size(12.5)
                                    .color(theme::ACCENT_DARKER),
                            );
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let mut auto = self.data.sync.auto_check_updates;
                        if ui.checkbox(&mut auto, "Automatically check for updates on startup").changed() {
                            let saved = self.store.load_checked().and_then(|mut data| {
                                data.sync.auto_check_updates = auto;
                                self.store.save(&data)
                            });
                            match saved {
                                Ok(()) => self.data.sync.auto_check_updates = auto,
                                Err(error) => self.toast("Setting not saved", &error.to_string(), true),
                            }
                        }
                        if ui.button("Check for updates").clicked() {
                            self.start_update_check(true);
                        }
                        if ui.button("Sync history").clicked() {
                            self.history_open = true;
                        }
                    });
                    ui.add_space(8.0);
                    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (heading, body) in HELP_SECTIONS {
                            ui.label(
                                RichText::new(*heading)
                                    .font(theme::bold(12.5))
                                    .color(theme::ACCENT_DARK),
                            );
                            ui.label(
                                RichText::new(*body)
                                    .size(12.5)
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.add_space(10.0);
                        }
                    });
                });
            });
    }

    fn show_notice(&mut self, ctx: &egui::Context) {
        if let Some((title, message)) = self.notice.take() {
            self.toast(&title, &message, true);
        }
        let now = Instant::now();
        self.toasts.retain(|toast| toast.expires > now);
        if self.toasts.is_empty() {
            return;
        }
        let mut dismissed = None;
        let mut open_updates = false;
        egui::Area::new(egui::Id::unique("application_toasts"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -36.0])
            .show(ctx, |ui| {
                ui.set_max_width(350.0);
                for (index, toast) in self.toasts.iter().enumerate() {
                    Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::BORDER))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(326.0);
                            ui.horizontal(|ui| {
                                let color = if toast.error {
                                    Color32::from_rgb(180, 49, 49)
                                } else {
                                    theme::ACCENT_DARK
                                };
                                ui.label(RichText::new(&toast.title).strong().color(color));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                                        dismissed = Some(index);
                                    }
                                });
                            });
                            ui.label(
                                RichText::new(&toast.message)
                                    .size(13.0)
                                    .color(theme::TEXT_PRIMARY),
                            );
                            if matches!(toast.title.as_str(), "Update available" | "Update ready")
                                && ui.small_button("View updates").clicked()
                            {
                                open_updates = true;
                                dismissed = Some(index);
                            }
                        });
                    ui.add_space(5.0);
                }
            });
        if let Some(index) = dismissed {
            self.toasts.remove(index);
        }
        if open_updates {
            self.update_dialog_open = true;
        }
        if let Some(expiry) = self.toasts.iter().map(|toast| toast.expires).min() {
            ctx.request_repaint_after(expiry.saturating_duration_since(now));
        }
    }

    // ------------------------------------------------------------------
    // Projector viewport
    // ------------------------------------------------------------------

    fn projector_view(&mut self, ui: &mut Ui) {
        if ui.input(|input| input.key_pressed(egui::Key::F5)) {
            self.projector_on = false;
            self.status_message = "Projector: off".into();
            return;
        }
        let (text, prefs, format, stage, bg, logo, media_transform, transition_started) =
            if let Some(frozen) = &self.frozen {
                (
                    frozen.slide_text.clone(),
                    frozen.prefs.clone(),
                    frozen.format.clone(),
                    frozen.stage,
                    if frozen.live_video {
                        self.background_texture
                            .clone()
                            .or_else(|| frozen.background_texture.clone())
                    } else {
                        frozen.background_texture.clone()
                    },
                    frozen.header_logo.clone(),
                    frozen.media_transform,
                    frozen.started,
                )
            } else {
                (
                    self.effective_slide_text(),
                    self.data.background_preferences.clone(),
                    self.format.clone(),
                    self.stage_mode,
                    self.background_texture.clone(),
                    self.header_logo.clone(),
                    self.selected_media_transform(),
                    self.transition_started,
                )
            };
        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::BLACK))
            .show(ui, |ui| {
                let size = ui.available_size();
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let painter = ui.painter_at(rect);
                let fitted = fit_aspect(
                    IRect::new(0, 0, rect.width() as i32, rect.height() as i32),
                    &prefs.aspect_ratio,
                );
                let canvas = Rect::from_min_size(
                    rect.min + vec2(fitted.x as f32, fitted.y as f32),
                    vec2(fitted.width as f32, fitted.height as f32),
                );
                let _ = paint_slide_canvas(
                    &painter,
                    canvas,
                    &text,
                    &format,
                    &prefs,
                    stage,
                    bg.as_ref(),
                    logo.as_ref(),
                    media_transform,
                    transition_started,
                );
            });
        if ui.input(|input| {
            input.key_pressed(egui::Key::Escape) || input.viewport().close_requested()
        }) {
            self.projector_on = false;
        }
        if self.workspace == Workspace::Songs {
            if let Some(index) = ui.input(numbered_slide_key) {
                if let Some(slide) = self.song_deck.slide_for_verse(index + 1) {
                    self.set_slide(slide);
                }
            }
        }
        if ui.input(|input| {
            input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowDown)
        }) {
            self.next_slide();
        }
        if ui.input(|input| {
            input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowUp)
        }) {
            self.previous_slide();
        }
        if ui.input(|input| input.key_pressed(egui::Key::F2)) {
            self.toggle_stage(StageMode::Black);
        }
        if ui.input(|input| input.key_pressed(egui::Key::F3)) {
            self.toggle_hide_text();
        }
        if ui.input(|input| input.key_pressed(egui::Key::F4)) {
            self.toggle_stage(StageMode::Logo);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.syncing {
            if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
                self.toggle_projector();
            }
            return;
        }
        let (save, new) = ctx.input(|input| {
            (
                input.modifiers.ctrl && input.key_pressed(egui::Key::S),
                input.modifiers.ctrl && input.key_pressed(egui::Key::N),
            )
        });
        if new {
            if self.workspace != Workspace::Songs {
                self.switch_workspace(Workspace::Songs);
            }
            self.new_song();
            return;
        }
        if save && self.workspace == Workspace::Songs {
            self.save_library();
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let keys = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::F2),
                input.key_pressed(egui::Key::F3),
                input.key_pressed(egui::Key::F4),
                input.key_pressed(egui::Key::F5),
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
                input.key_pressed(egui::Key::ArrowUp),
                input.key_pressed(egui::Key::ArrowDown),
                input.key_pressed(egui::Key::PageUp),
                input.key_pressed(egui::Key::PageDown),
                input.modifiers.ctrl,
                numbered_slide_key(input),
            )
        });
        if keys.0 {
            self.toggle_stage(StageMode::Black);
        }
        if keys.1 {
            self.toggle_hide_text();
        }
        if keys.2 {
            self.toggle_stage(StageMode::Logo);
        }
        if keys.3 {
            self.toggle_projector();
        }
        if !typing && self.active_tab != RibbonTab::Help && self.workspace == Workspace::Songs {
            if let Some(index) = keys.11 {
                if let Some(slide) = self.song_deck.slide_for_verse(index + 1) {
                    self.set_slide(slide);
                }
            }
        }
        if typing || self.projector_on || self.active_tab == RibbonTab::Help {
            return;
        }
        if self.workspace == Workspace::Bible {
            if keys.4 || keys.8 {
                self.previous_slide();
            }
            if keys.5 || keys.9 {
                self.next_slide();
            }
            return;
        }
        if keys.10 {
            if keys.8 {
                self.previous_verse_slide();
            }
            if keys.9 {
                self.next_verse_slide();
            }
            return;
        }
        if keys.4 {
            self.previous_slide();
        }
        if keys.5 {
            self.next_slide();
        }
        if keys.6 {
            self.previous_slide();
        }
        if keys.7 {
            self.next_slide();
        }
        if keys.8 {
            self.previous_slide();
        }
        if keys.9 {
            self.next_slide();
        }
    }
}

impl eframe::App for ProjectorApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_load(&ctx);
        self.poll_async(&ctx);
        self.poll_queue_retry(&ctx);
        self.poll_updates(&ctx);
        self.poll_video(&ctx);
        self.handle_shortcuts(&ctx);

        // Optional screenshot mode used to check the real rendered layout.
        if let Some(path) = self.screenshot_path.clone() {
            self.screenshot_frames += 1;
            let waiting_for_video = self.video_player.is_some()
                && self.background_texture.is_none()
                && self.screenshot_frames < 120;
            if self.screenshot_frames < 5 || self.loading_rx.is_some() || waiting_for_video {
                ctx.request_repaint_after(Duration::from_millis(30));
            } else if !self.screenshot_requested {
                self.screenshot_requested = true;
                let state = self.screenshot_state.clone();
                let image_path = path.clone();
                ctx.request_screenshot(move |image| {
                    let [width, height] = image.resolution();
                    let raw = image.as_raw().to_vec();
                    let result = match image::RgbaImage::from_raw(width as u32, height as u32, raw)
                    {
                        Some(buffer) => buffer.save(&image_path).map_err(|error| error.to_string()),
                        None => Err("Screenshot buffer size did not match".to_string()),
                    };
                    if let Ok(mut guard) = state.lock() {
                        *guard = Some(result);
                    }
                });
            } else {
                let result = self
                    .screenshot_state
                    .lock()
                    .ok()
                    .and_then(|guard| guard.clone());
                if let Some(result) = result {
                    match result {
                        Ok(()) => eprintln!("Screenshot saved: {}", path.display()),
                        Err(error) => eprintln!("Screenshot failed: {error}"),
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(30));
                }
            }
        }

        if ui.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::F1)) {
            self.ribbon_collapsed = !self.ribbon_collapsed;
        }
        egui::Panel::top("header")
            .exact_size(40.0)
            .frame(Frame::new().fill(theme::HEADER_BG))
            .show(ui, |ui| self.show_header(ui));
        if !self.ribbon_collapsed {
            egui::Panel::top("ribbon")
                .frame(Frame::new().fill(theme::SURFACE))
                .show(ui, |ui| self.show_ribbon(ui));
        }
        egui::Panel::bottom("status")
            .exact_size(24.0)
            .frame(Frame::new().fill(theme::STATUS_BG))
            .show(ui, |ui| self.show_status(ui));
        self.show_workspace(ui);
        self.show_pair_dialog(&ctx);
        self.show_sync_history(&ctx);
        self.show_conflict_dialog(&ctx);
        self.show_updates(&ctx);
        self.show_aspect_ratio_dialog(&ctx);
        self.show_notice(&ctx);
        self.show_sync_overlay(&ctx);

        if self.projector_on && self.screenshot_path.is_none() {
            let mut builder = egui::ViewportBuilder::default()
                .with_title("MPH media display")
                .with_decorations(false)
                .with_active(true);
            if let Some(monitor) = projector_monitor_index(frame) {
                builder = builder.with_monitor(monitor).with_fullscreen(true);
            } else {
                builder = builder.with_inner_size([1280.0, 720.0]);
            }
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("mph_projector"),
                builder,
                |ui, _class| {
                    self.projector_view(ui);
                },
            );
        }
    }
}

// ----------------------------------------------------------------------
// Rendering helpers
// ----------------------------------------------------------------------

fn paint_slide_canvas(
    painter: &egui::Painter,
    canvas: Rect,
    text: &str,
    format: &UiFormat,
    prefs: &BackgroundPreferences,
    stage: StageMode,
    background_texture: Option<&TextureHandle>,
    logo_texture: Option<&TextureHandle>,
    media_transform: (f32, f32, f32),
    transition_started: Instant,
) -> bool {
    if canvas.width() <= 1.0 || canvas.height() <= 1.0 {
        return false;
    }
    if stage == StageMode::Black {
        painter.rect_filled(canvas, CornerRadius::same(0), Color32::BLACK);
        return false;
    }

    // Background colour and image.
    let bg = argb_to_color(prefs.background_color_argb);
    painter.rect_filled(canvas, CornerRadius::same(0), bg);
    if let Some(texture) = background_texture {
        let source = texture.resolution_vec2();
        if source.x > 0.0 && source.y > 0.0 {
            let image_rect = transformed_media_rect(canvas, source, media_transform);
            painter.with_clip_rect(canvas).image(
                texture.id(),
                image_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
    if let Some((alpha, overlay)) = brightness_overlay(prefs.brightness) {
        let color = match overlay {
            OverlayColor::Black => Color32::from_black_alpha(alpha),
            OverlayColor::White => Color32::from_white_alpha(alpha),
        };
        painter.rect_filled(canvas, CornerRadius::same(0), color);
    }

    let mut transitioning = false;
    if stage == StageMode::Logo {
        if let Some(logo) = logo_texture {
            let source = logo.resolution_vec2();
            // Match the logo's light background and fit the entire image on screen.
            painter.rect_filled(
                canvas,
                CornerRadius::same(0),
                Color32::from_rgb(248, 248, 248),
            );
            let scale =
                (canvas.width() / source.x.max(1.0)).min(canvas.height() / source.y.max(1.0));
            let rect = Rect::from_center_size(canvas.center(), source * scale);
            painter.image(
                logo.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        return false;
    }
    if stage != StageMode::Slide {
        return false;
    }

    let canvas_i = IRect::new(0, 0, canvas.width() as i32, canvas.height() as i32);
    let area = text_area(canvas_i).rect;
    let area_rect = Rect::from_min_size(
        canvas.min + vec2(area.x, area.y),
        vec2(area.width, area.height),
    );

    let spec = parse_transition(&prefs.slide_transition);
    let duration_ms = prefs.transition_duration_ms.clamp(100, 2000) as u64;
    let elapsed = transition_started.elapsed().as_millis() as f32;
    let progress = (elapsed / duration_ms as f32).clamp(0.0, 1.0);
    if spec.kind != SlideTransitionKind::None && progress < 1.0 {
        transitioning = true;
    }

    let base_size = base_font_size(canvas.width() as i32, format.font_size);
    let family = font_family_for(&format.font_family);
    let color = format.text_color;
    let line_height_factor = (1.2 * format.line_spacing.max(0.8)).max(1.0);

    let make_job = |size: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = area.width;
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: FontId::new(size, family.clone()),
                color,
                italics: format.italic,
                line_height: Some((size * line_height_factor).round()),
                ..Default::default()
            },
        );
        job
    };

    let fitted_size = if prefs.auto_fit {
        fit_font_size(base_size, |size| {
            let galley = painter.layout_job(make_job(size as f32, color));
            galley.size().x <= area.width + 0.5 && galley.size().y <= area.height + 0.5
        }) as f32
    } else {
        base_size
    };

    let alpha = if spec.kind != SlideTransitionKind::None {
        match spec.kind {
            SlideTransitionKind::Scan => 1.0,
            _ => progress,
        }
    } else {
        1.0
    };
    let visible_color = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        ((color.a() as f32) * alpha).round().clamp(0.0, 255.0) as u8,
    );

    let galley = painter.layout_job(make_job(fitted_size, visible_color));
    let size = galley.size();
    let x = match format.alignment.as_str() {
        "Left" => area_rect.min.x,
        "Right" => area_rect.max.x - size.x,
        _ => area_rect.center().x - size.x * 0.5,
    };
    let y = area_rect.center().y - size.y * 0.5;
    let pos = pos2(x, y);

    let target_painter = if spec.kind == SlideTransitionKind::Scan && progress < 1.0 {
        let reveal = reveal_rectangle(
            FRect::new(area.x, area.y, area.width, area.height),
            progress,
            &spec.direction,
        );
        let clip = Rect::from_min_size(
            canvas.min + vec2(reveal.x, reveal.y),
            vec2(reveal.width, reveal.height),
        );
        painter.with_clip_rect(clip.intersect(canvas))
    } else {
        painter.clone()
    };

    if format.shadow {
        let shadow_galley = target_painter.layout_job(make_job(
            fitted_size,
            Color32::from_black_alpha((140.0 * alpha) as u8),
        ));
        let offset = (fitted_size * 0.045).clamp(1.0, 5.0);
        target_painter.galley(pos + vec2(offset, offset), shadow_galley, Color32::WHITE);
    }
    target_painter.galley(pos, galley.clone(), Color32::WHITE);
    if format.bold {
        let offset = (fitted_size * 0.018).clamp(0.4, 1.6);
        target_painter.galley(pos + vec2(offset, 0.0), galley.clone(), Color32::WHITE);
    }
    if format.underline {
        let thickness = (fitted_size * 0.055).clamp(1.0, 5.0);
        target_painter.line_segment(
            [
                pos2(pos.x, pos.y + size.y + thickness),
                pos2(pos.x + size.x, pos.y + size.y + thickness),
            ],
            Stroke::new(thickness, visible_color),
        );
    }
    transitioning
}

fn transformed_media_rect(canvas: Rect, source: egui::Vec2, transform: (f32, f32, f32)) -> Rect {
    let cover = (canvas.width() / source.x.max(1.0)).max(canvas.height() / source.y.max(1.0));
    let scale = if transform.0.is_finite() {
        transform.0.clamp(0.1, 5.0)
    } else {
        1.0
    };
    let offset_x = if transform.1.is_finite() {
        transform.1.clamp(-2.0, 2.0)
    } else {
        0.0
    };
    let offset_y = if transform.2.is_finite() {
        transform.2.clamp(-2.0, 2.0)
    } else {
        0.0
    };
    let size = source * cover * scale;
    let offset = vec2(offset_x * canvas.width(), offset_y * canvas.height());
    Rect::from_center_size(canvas.center() + offset, size)
}

/// Resize a media rect from one corner while keeping the opposite corner fixed
/// and preserving the media aspect ratio (OBS-style corner drag).
fn resize_media_transform(
    canvas: Rect,
    start_rect: Rect,
    anchor: egui::Pos2,
    corner: egui::Pos2,
    start_pointer: egui::Pos2,
    pointer: egui::Pos2,
    start_scale: f32,
) -> (f32, f32, f32) {
    let diagonal = corner - anchor;
    let denom = diagonal.x * diagonal.x + diagonal.y * diagonal.y;
    let factor = if denom > 1.0 {
        (pointer - anchor).dot(diagonal) / denom
    } else {
        pointer.distance(start_rect.center()) / start_pointer.distance(start_rect.center()).max(1.0)
    };
    let scale = (start_scale * factor).clamp(0.1, 5.0);
    let actual_factor = scale / start_scale.max(0.001);
    let center = anchor + (start_rect.center() - anchor) * actual_factor;
    let offset_x = (center.x - canvas.center().x) / canvas.width().max(1.0);
    let offset_y = (center.y - canvas.center().y) / canvas.height().max(1.0);
    (scale, offset_x, offset_y)
}

fn font_family_for(name: &str) -> FontFamily {
    if crate::fonts::SYSTEM_FONTS
        .iter()
        .any(|(family, _)| *family == name)
        || matches!(
            name,
            "Nirmala UI"
                | "Noto Sans Telugu"
                | "Noto Serif Telugu"
                | "Ramabhadra"
                | "Baloo Tammudu 2"
        )
    {
        FontFamily::Name(name.into())
    } else {
        FontFamily::Proportional
    }
}

// ----------------------------------------------------------------------
// Small custom rows and helpers
// ----------------------------------------------------------------------

fn song_row(ui: &mut Ui, title: &str, subtitle: &str, selected: bool) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let fill = if selected {
            theme::ACCENT_LIGHT
        } else if response.hovered() {
            theme::SURFACE_HOVER
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(4), fill);
        }
        if selected {
            painter.rect_filled(
                Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
                CornerRadius::same(1),
                theme::ACCENT,
            );
        }
        painter.text(
            pos2(rect.min.x + 12.0, rect.min.y + 13.0),
            Align2::LEFT_CENTER,
            shorten(&display_title(title), 30),
            if selected {
                theme::bold(13.0)
            } else {
                theme::proportional(13.0)
            },
            if selected {
                theme::ACCENT_DARK
            } else {
                theme::TEXT_PRIMARY
            },
        );
        painter.text(
            pos2(rect.min.x + 12.0, rect.min.y + 29.0),
            Align2::LEFT_CENTER,
            shorten(subtitle, 36),
            theme::proportional(10.5),
            theme::TEXT_SECONDARY,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn slide_row(ui: &mut Ui, label: &str, text: &str, selected: bool) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let fill = if selected {
            theme::ACCENT
        } else if response.hovered() {
            theme::SURFACE_HOVER
        } else {
            Color32::WHITE
        };
        painter.rect_filled(rect, CornerRadius::same(4), fill);
        if !selected {
            painter.line_segment(
                [pos2(rect.min.x, rect.max.y), pos2(rect.max.x, rect.max.y)],
                Stroke::new(1.0, theme::BORDER_SUBTLE),
            );
        }
        let label_rect = Rect::from_min_size(rect.min + vec2(8.0, 0.0), vec2(32.0, rect.height()));
        painter.text(
            label_rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::bold(11.0),
            if selected {
                Color32::WHITE
            } else {
                theme::ACCENT_DARK
            },
        );
        painter.text(
            pos2(rect.min.x + 46.0, rect.center().y),
            Align2::LEFT_CENTER,
            shorten(text, 38),
            theme::proportional(12.0),
            if selected {
                Color32::WHITE
            } else {
                theme::TEXT_PRIMARY
            },
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn media_tile(
    ui: &mut Ui,
    thumbnails: &mut crate::thumbnails::Thumbnails,
    asset: &BackgroundAsset,
    video: bool,
    selected: bool,
    size: egui::Vec2,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let key = crate::thumbnails::Key::new(&asset.file_path, video);
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, Color32::from_gray(35));
    if let Some(texture) = thumbnails.get(&key) {
        let [w, h] = texture.resolution();
        let scale = (rect.width() / w.max(1) as f32).min(rect.height() / h.max(1) as f32);
        let image_rect =
            Rect::from_center_size(rect.center(), vec2(w as f32 * scale, h as f32 * scale));
        painter.image(
            texture.id(),
            image_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if video { "▶" } else { "▧" },
            FontId::proportional(13.0),
            Color32::LIGHT_GRAY,
        );
    }
    if selected || response.hovered() {
        painter.rect_stroke(
            rect,
            2.0,
            Stroke::new(if selected { 2.0 } else { 1.0 }, theme::ACCENT),
            StrokeKind::Inside,
        );
    }
    response.on_hover_text(&asset.name).clicked()
}

fn number_columns(
    ui: &mut Ui,
    numbers: &[i32],
    selected: Option<i32>,
    width: f32,
    clicked: &mut Option<i32>,
) {
    let rows = numbers.len().div_ceil(3).max(1);
    let tile_width = ((width - 16.0) / 3.0).max(18.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for column in numbers.chunks(rows) {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                for &number in column {
                    if ui
                        .add_sized(
                            vec2(tile_width, 22.0),
                            egui::Button::new(RichText::new(number.to_string()).size(10.5))
                                .selected(selected == Some(number)),
                        )
                        .clicked()
                    {
                        *clicked = Some(number);
                    }
                }
            });
        }
    });
}

fn numbered_slide_key(input: &egui::InputState) -> Option<usize> {
    if input.modifiers.ctrl || input.modifiers.alt || input.modifiers.command {
        return None;
    }
    [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
        egui::Key::Num6,
        egui::Key::Num7,
        egui::Key::Num8,
        egui::Key::Num9,
    ]
    .iter()
    .position(|key| input.key_pressed(*key))
}

fn bible_book_color(index: usize) -> Color32 {
    let colors = [
        Color32::from_rgb(139, 82, 40),
        Color32::from_rgb(172, 92, 18),
        Color32::from_rgb(158, 42, 64),
        Color32::from_rgb(125, 47, 116),
        Color32::from_rgb(57, 73, 145),
        Color32::from_rgb(20, 113, 78),
    ];
    let group = match index {
        0..=4 => 0,
        5..=17 => 1,
        18..=21 => 2,
        22..=38 => 3,
        39..=43 => 4,
        _ => 5,
    };
    colors[group]
}

fn display_title(title: &str) -> String {
    if title.trim().is_empty() {
        "Untitled song".into()
    } else {
        title.to_string()
    }
}

fn shorten(text: &str, max_chars: usize) -> String {
    let single = text.replace(['\r', '\n'], " ");
    if single.chars().count() <= max_chars {
        single
    } else {
        let mut out: String = single.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn color_label(color: Color32) -> &'static str {
    match (color.r(), color.g(), color.b()) {
        (255, 255, 255) => "white",
        (255, 222, 0) => "yellow",
        (0, 0, 0) => "black",
        (134, 169, 214) => "blue",
        (119, 163, 66) => "green",
        _ => "custom",
    }
}

fn transition_display(value: &str) -> String {
    if value.eq_ignore_ascii_case("none") {
        "No animation".into()
    } else {
        value.to_string()
    }
}

fn stage_label(stage: StageMode) -> &'static str {
    match stage {
        StageMode::Slide => "Live text",
        StageMode::Background => "Background only",
        StageMode::Black => "Black",
        StageMode::Logo => "Logo",
    }
}

fn reference_label(reference: &BibleReference) -> String {
    if reference.end > reference.start {
        format!(
            "{} {}:{}-{}",
            reference.book, reference.chapter, reference.start, reference.end
        )
    } else {
        format!(
            "{} {}:{}",
            reference.book, reference.chapter, reference.start
        )
    }
}

fn argb_to_color(argb: i32) -> Color32 {
    let value = argb as u32;
    Color32::from_rgba_unmultiplied(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
        ((value >> 24) & 0xFF) as u8,
    )
}

fn color_to_argb(color: Color32) -> i32 {
    ((color.a() as u32) << 24
        | (color.r() as u32) << 16
        | (color.g() as u32) << 8
        | color.b() as u32) as i32
}

fn char_range_to_byte_range(text: &str, range: &Range<usize>) -> Range<usize> {
    let start = char_to_byte(text, range.start);
    let end = char_to_byte(text, range.end);
    start.min(end)..start.max(end)
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

/// Choose a projector monitor: use a screen that is not the main window's
/// screen. When the main window is on the primary display, this is the second
/// screen. If the monitor of the main window is unknown, prefer monitor 1.
fn choose_projector_monitor(count: usize, current: Option<usize>) -> Option<usize> {
    if count < 2 {
        return None;
    }
    if let Some(current) = current {
        (0..count).find(|index| *index != current)
    } else {
        Some(1.min(count - 1))
    }
}

fn projector_monitor_index(frame: &eframe::Frame) -> Option<usize> {
    let window = frame.winit_window()?;
    let monitors: Vec<_> = window.available_monitors().collect();
    let current = window
        .current_monitor()
        .and_then(|current| monitors.iter().position(|monitor| monitor == &current));
    choose_projector_monitor(monitors.len(), current)
}

fn ribbon_caption(tab: RibbonTab, index: usize) -> Option<&'static str> {
    match tab {
        RibbonTab::Text => [
            "Clipboard",
            "Slide layout",
            "Font",
            "Paragraph",
            "Colors",
            "Animation",
            "Cloud sync",
        ]
        .get(index)
        .copied(),
        RibbonTab::Background => ["Colour", "Image", "Video", "Brightness", "Aspect ratio"]
            .get(index)
            .copied(),
        RibbonTab::Help => [
            "Getting started",
            "Keyboard shortcuts",
            "Library",
            "Backup",
            "Cloud sync",
        ]
        .get(index)
        .copied(),
    }
}

fn format_bible_verses_title(verses: &[BibleVerse], bible_name: &str) -> String {
    let Some(first) = verses.first() else {
        return bible_name.to_string();
    };
    let reference = if verses.len() == 1 {
        first.reference()
    } else {
        let same_chapter = verses
            .iter()
            .all(|v| v.book == first.book && v.chapter == first.chapter);
        if same_chapter {
            let numbers: Vec<i32> = verses.iter().map(|v| v.verse).collect();
            let consecutive = numbers.windows(2).all(|pair| pair[1] == pair[0] + 1);
            if consecutive {
                format!(
                    "{} {}:{}-{}",
                    first.book,
                    first.chapter,
                    numbers[0],
                    numbers[numbers.len() - 1]
                )
            } else {
                let list = numbers
                    .iter()
                    .map(|number| number.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{} {}:{}", first.book, first.chapter, list)
            }
        } else {
            verses
                .iter()
                .map(|verse| verse.reference())
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    format!("{reference} ({bible_name})")
}

const HELP_SECTIONS: &[(&str, &str)] = &[
    (
        "QUICK START",
        "1. Use Song library or Bible above the workspace. 2. Choose a song or type a Bible reference. 3. Edit lyrics or formatting; slides update as you work. 4. Select a slide and press F5 to open the projector window.",
    ),
    (
        "SONG LIBRARY",
        "Search filters titles and lyrics. Sort changes the order. Ctrl+N starts a song and Ctrl+S saves it. Delete removes a local song or, when paired, its linked website song.",
    ),
    (
        "SLIDES AND VERSES",
        "A blank line starts the next verse. Max lines sets how many lyric lines fit on one slide. Optional Fit lyrics to screen wraps long lines and shrinks the font to fit. Arrow keys move between slides; Ctrl+Page Up/Down moves by verse; 1-9 jumps to a verse.",
    ),
    (
        "TEXT RIBBON",
        "Font, size, bold, italic, underline, shadow, colour, alignment, spacing, and animation apply to both song lyrics and Bible verses. Paste uses text copied inside this app; Copy and Cut also write the selection to the system clipboard.",
    ),
    (
        "BACKGROUND RIBBON",
        "Pick a solid colour, import or delete images and videos, search images or videos by name, and choose a preset or custom width:height ratio. The live preview and projector use the same fitted screen area. Images and videos play in both. Drag the selected image or video in the preview to move it, or drag a corner to resize it; Reset in the Live slide card restores its position and size when changed. Use the ▾ menu to open the image or video folder. Video playback uses the bundled ffmpeg.exe; no system ffmpeg is needed. Use Pause, Restart, and Loop to control the video.",
    ),
    (
        "SERVICE AGENDA",
        "Add the current song from the song library or the selected verse/range from the Bible (click, Shift-click or drag across verses in the Bible workspace to select several at once). Click an item to load it. Update replaces the selected item with the current selection. Remove, Up, and Down change the list. Save and Import use .mphagenda or JSON files.",
    ),
    (
        "STAGE AND PROJECTOR",
        "Use the chevron button in the header or Ctrl+F1 to collapse or expand the ribbon. F2 sends a black screen, F3 hides the slide text so only the background shows, F4 shows the logo, and F5 opens or closes the projector window. F3 toggles text hiding on its own: switching backgrounds, videos or slides no longer brings the text back, and the frozen output keeps your hide-text choice. F5 opens or closes the projector window. Esc closes the projector window. The snowflake button beside Live slide freezes the slide, layout, stage and media position/size on the projector while you keep editing in the preview; a playing video keeps playing live on the projector while frozen, and click it again to resume live output.",
    ),
    (
        "BIBLE",
        "The Bible workspace has the agenda and colour-coded books/chapters/verses on the left, and the full verse text above the live preview (with media controls across the top) on the right. Enter a reference like John 3:16 or Luke 1:1-4 and press Enter or Go. Click, Shift-click or drag across verses to select a range, then Add to agenda saves it as one item such as Luke 1:1-4. Import Bible accepts a JSON translation or a VideoPsalm SQLite .db file.",
    ),
    (
        "SAVED DATA, SYNC, AND BACKUP",
        "Songs, agenda, Bibles, and preferences are saved to your local MPH Songs folder. Save in the song editor writes to the cloud when this computer is paired. Pair with a code from the website, then use Sync now or Refresh now. Help > Export and Import move the whole library in a .mphbundle file.",
    ),
];

#[cfg(test)]
mod monitor_tests {
    use super::choose_projector_monitor;

    #[test]
    fn one_monitor_stays_on_primary() {
        assert_eq!(choose_projector_monitor(1, Some(0)), None);
        assert_eq!(choose_projector_monitor(1, None), None);
        assert_eq!(choose_projector_monitor(0, None), None);
    }

    #[test]
    fn second_monitor_is_chosen_when_app_is_on_primary() {
        assert_eq!(choose_projector_monitor(2, Some(0)), Some(1));
        assert_eq!(choose_projector_monitor(3, Some(0)), Some(1));
    }

    #[test]
    fn projector_uses_a_different_monitor_from_the_app() {
        assert_eq!(choose_projector_monitor(2, Some(1)), Some(0));
        assert_eq!(choose_projector_monitor(3, Some(2)), Some(0));
    }

    #[test]
    fn unknown_current_monitor_prefers_the_second_screen() {
        assert_eq!(choose_projector_monitor(2, None), Some(1));
        assert_eq!(choose_projector_monitor(3, None), Some(1));
    }
}

#[cfg(test)]
mod media_transform_tests {
    use super::{resize_media_transform, transformed_media_rect};
    use eframe::egui::{pos2, vec2, Rect};

    #[test]
    fn corner_resize_keeps_opposite_corner_and_aspect_ratio() {
        let canvas = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let source = vec2(60.0, 60.0);
        let start_rect = transformed_media_rect(canvas, source, (1.0, 0.0, 0.0));
        let corner = start_rect.right_bottom();
        let anchor = start_rect.left_top();
        let pointer = pos2(150.0, 150.0);

        let transform =
            resize_media_transform(canvas, start_rect, anchor, corner, corner, pointer, 1.0);
        let resized = transformed_media_rect(canvas, source, transform);

        assert!((resized.left_top().x - anchor.x).abs() < 0.01);
        assert!((resized.left_top().y - anchor.y).abs() < 0.01);
        assert!((resized.width() / resized.height() - 1.0).abs() < 0.01);
        assert!((resized.width() - 150.0).abs() < 0.01);
    }

    #[test]
    fn corner_resize_shrinks_without_flipping() {
        let canvas = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let source = vec2(60.0, 60.0);
        let start_rect = transformed_media_rect(canvas, source, (1.0, 0.0, 0.0));
        let corner = start_rect.left_top();
        let anchor = start_rect.right_bottom();
        let transform = resize_media_transform(
            canvas,
            start_rect,
            anchor,
            corner,
            corner,
            pos2(50.0, 50.0),
            1.0,
        );
        let resized = transformed_media_rect(canvas, source, transform);

        assert!((resized.right_bottom().x - anchor.x).abs() < 0.01);
        assert!((resized.right_bottom().y - anchor.y).abs() < 0.01);
        assert!((resized.width() - 50.0).abs() < 0.01);
    }
}

#[cfg(test)]
mod bible_title_tests {
    use super::format_bible_verses_title;
    use mph_core::BibleVerse;

    fn verse(book: &str, chapter: i32, number: i32) -> BibleVerse {
        BibleVerse {
            book: book.into(),
            chapter,
            verse: number,
            ..BibleVerse::default()
        }
    }

    #[test]
    fn consecutive_verses_become_one_range() {
        let verses = vec![
            verse("Luke", 1, 1),
            verse("Luke", 1, 2),
            verse("Luke", 1, 3),
            verse("Luke", 1, 4),
        ];
        assert_eq!(
            format_bible_verses_title(&verses, "TELV-BSI"),
            "Luke 1:1-4 (TELV-BSI)"
        );
    }

    #[test]
    fn non_consecutive_verses_are_comma_separated() {
        let verses = vec![verse("Luke", 1, 1), verse("Luke", 1, 3)];
        assert_eq!(
            format_bible_verses_title(&verses, "TELV-BSI"),
            "Luke 1:1,3 (TELV-BSI)"
        );
    }

    #[test]
    fn single_verse_keeps_its_reference() {
        let verses = vec![verse("John", 3, 16)];
        assert_eq!(
            format_bible_verses_title(&verses, "TELV-BSI"),
            "John 3:16 (TELV-BSI)"
        );
    }
}
