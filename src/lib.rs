//! Headless core for the MPH Songs projector (ChurchProjector) port.
//!
//! Data model, JSON persistence compatible with the C# app, song identity,
//! slide engine, Bible reference parsing, render math, bundles, and sync.

pub mod bible;
pub mod bundle;
pub mod identity;
pub mod model;
pub mod render;
pub mod ribbon;
pub mod slides;
pub mod store;
pub mod sync;
pub mod sync_activity;
pub mod update;

pub use bible::{
    book_names, chapter_numbers, find_book, parse_agenda_title, parse_reference,
    resolve_agenda_reference, verses_in_reference, BibleReference, ResolvedAgendaReference,
};
pub use bundle::{export_bundle, import_bundle};
pub use identity::{
    is_same_song, lyrics_match, normalize_lyrics, normalize_title, titles_match,
    MIN_LYRICS_MATCH_LEN,
};
pub use model::*;
pub use render::{
    base_font_size, brightness_overlay, cover, diamond_path, fit_aspect, fit_font_size,
    parse_aspect_ratio, parse_transition, reveal_rectangle, text_area, FRect, IRect, OverlayColor,
    SlideTransitionKind, SlideTransitionSpec, StageMode, TextArea, TRANSITION_CHOICES,
};
pub use ribbon::{
    group_widths, has_separator, layout_ribbon_groups, RibbonGroupPlacement, RibbonRowLayout,
    RibbonTab, BACKGROUND_GROUP_WIDTHS, GROUP_HEIGHT, HELP_GROUP_WIDTHS, TEXT_GROUP_WIDTHS,
};
pub use slides::{wrap_lines, SlideDeck, AUTO_FIT_MAX_WIDTH, NEWLINE, PLACEHOLDER_SLIDE};
pub use store::{bible_from_verses, LocalDataStore, StoreError, StorePaths};
pub use sync::{
    apply_api_song, clear_device_auth, load_device_auth, matches_api_song, normalize_song_language,
    normalize_song_tags, pull_merge, push_songs, save_device_auth, to_api_song, ApiError,
    DeviceAuthState, PullStats, PushRequest, PushStats, SongApiClient, SyncSummary,
};
