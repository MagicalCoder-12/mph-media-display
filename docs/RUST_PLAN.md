# Rust implementation plan

Goal: rebuild MPH Songs (church projector) in Rust without losing data compatibility with the existing C# app and the MPHSongs website API. Work is split into subsystems; each subsystem is implemented, tested, and accepted before the next one starts.

Workspace: `D:\programs\Apps\MPH_Projector_rust` (crate `mph-projector-core`, library `mph_core` + CLI `mph-core`).

## Compatibility invariants (must hold in every subsystem)

1. Read and write `%LOCALAPPDATA%\MPH Songs\library.json` and `agenda.json` with the same PascalCase JSON fields and defaults.
2. Keep `Song.Id` (local GUID) and `Song.SourceId` (Mongo `_id`) separate; sync decisions key on `SourceId`.
3. Keep sync rules: web owns `source == "web"` songs; desktop owns `source == "desktop"`; `expectedUpdatedAt` + 409 conflict flow; no delete call; creates need the device Bearer token.
4. Keep the slide/verse model: blank-line verses, blank-line-separated chunks, `max_lines` chunking, `verse_slide_indexes` as the single source of truth, placeholder text for empty lyrics.
5. Keep the bundled font names and the render order/layout math so output matches the current projector.
6. Do not reintroduce hardcoded paths or secrets; read `syncconfig.json` and `device.json`.

## Subsystem 1 — Core domain (implemented, validated)

Modules: `model`, `store`, `identity`, `slides`, `bible`, `render`.

| Area | Ported from | Status |
|---|---|---|
| Models + defaults + JSON field names | `DataStore.cs`, `SongApiClient.cs` DTOs | Done |
| `library.json` / `agenda.json` load + atomic save, sync config, background/logo import/discovery, JSON Bible import + `.vpc` rejection | `LocalDataStore`, `SyncConfig`, `Form1.Library.cs` helpers | Done (SQLite Bible import deferred) |
| Normalized title/lyrics identity (NFKC, case, punctuation, combining marks) | `SongIdentity.cs` | Done |
| Slide engine: lyrics to slides, AutoFit wrap, verse navigation, Bible slides | `RebuildSlides`, `WrapLinesForAutoFit`, `ShowBibleVerses` | Done |
| Bible reference parsing, agenda title split, translation resolution | `GoToReference`, `TryLoadAgendaBibleReference` | Done; no panics |
| Render math: aspect fit, cover, text area, base font, AutoFit binary search, brightness, transition parser + reveal/diamond geometry | `PresentationTheme.cs`, `SlideTransitions.cs` | Done |
| Tests | `tests/core.rs` | 23 tests, all passing |

Acceptance: `cargo test` passes (23/23); `mph-core inspect` reads the real 27 MB `library.json` read-only and reports 149 songs, 4 agenda items, 1 Bible (31,101 verses), 73 backgrounds, and 4/4 Bible agenda references resolved without errors.

Deferred within subsystem 1 (next small slices):
- SQLite VideoPsalm Bible import (`rusqlite`, read-only).
- `.mphbundle` ZIP export/import (media copy + library JSON).
- AppData normalization on load (language/tag/owner/date cleanup currently done by `Form1` constructor).
- `app.json` compatibility output: intentionally not written (dead file in C#).

## Subsystem 2 — Sync domain and API client

- HTTP client (`reqwest` blocking or async with tokio; single runtime owned by app) with 15 s timeout.
- Endpoints: `GET /api/songs`, `POST /api/songs` (Bearer token), `PUT /api/songs/{id}` (with `expectedUpdatedAt`), `POST /api/auth/pair`, `POST /api/auth/refresh`, `POST /api/auth/revoke`.
- Single-flight refresh guard (mutex + expiry check with 90 s margin), token persistence in `device.json` keyed by base URL.
- Pure merge functions: `pull_merge(local, remote)`, `plan_push(local, remote)`, `matches_api_song`, `to_api_song`, `apply_api_song`, duplicate/link rules. Keep them pure so they can be tested without I/O.
- Error model: `Conflict { server_song }`, `Duplicate { existing_id, title }`, `Unauthorized`, `Network`; no swallowing at the domain level; UI decides the message.
- Tests: mock server (e.g. `wiremock` or a tiny `TcpListener` fixture) for pull, push, 409 conflict, duplicate 409, token refresh + rotation, 401 retry once.
- Acceptance: local edits survive offline failures; pull never overwrites desktop-owned songs; conflict flow matches C#.

## Subsystem 3 — Rendering backend (headless first, then GPU)

- Font shaping: use `fontdb` + `cosmic-text` or `swash`/`rustybuzz` for Telugu and Latin; bundle the four OFL fonts from the source repo; measure text with the same shaping engine used to draw (single source of truth for wrap and AutoFit).
- Scene model: build a render scene from `PresentationTheme` + slide text + stage + canvas size using `render` math (already in core). Scene contains background image, text runs with positions/sizes, logo, overlays, transition clip/opacity.
- Backend A: software rasterizer (tiny-skia) for preview and tests; render to RGBA buffer and compare golden layouts.
- Backend B: Win32 window(s) (`windows` crate) + present via `winit`/`softbuffer` or Direct2D/WGPU for the projector; one window per screen, borderless topmost, DPI aware, no taskbar.
- Images: `image` crate; background cover scaling. Video: Windows Media Foundation or `mpv`/FFmpeg sidecar; start with `MediaElement`-equivalent via Media Foundation; fall back to image-only build if codec work is too large.
- Transitions: progress/timer in core; animation parameters already defined; WPF and WinForms differences resolved into one implementation (proportional text area from WinForms is the reference).
- Tests: golden image tests for aspect fit, text area, brightness, transition clips; font fallback for all four Telugu fonts.

## Subsystem 4 — Desktop UI shell

- Framework choice: `eframe`/`egui` for fast iteration or native Win32 (`windows-rs`) for ribbon fidelity. Recommendation: `egui` first for the operator UI, keep the projector window separate.
- Layout: header, ribbon tabs (Text, Background, Bible), song workspace (library/search/sort, editor, slide list, agenda, preview), Bible workspace, Help.
- State: one `App` struct owning `AppData`, `PresentationTheme`, `SlideDeck`, selection, `_updating` equivalent replaced by explicit event/command handling (immediate-mode UI avoids the reentrancy bug class).
- Keyboard: implement the table from `docs/FEATURES.md`; route projector navigation and F2-F5 stage keys.
- Dialogs: save/open file dialogs (`rfd`), colour picker, pair device, conflict three-way dialog.
- Background watcher: `notify` crate with debounce, same discovery rules.
- Acceptance: parity checklist per feature doc; manual walk-through of a service flow; no panic on malformed input.

## Subsystem 5 — Media, persistence extras, packaging

- Background thumbnails (image decode + resize + disk cache) and gallery widgets.
- SQLite VideoPsalm Bible import.
- `.mphbundle` export/import.
- Crash log location and structured logging (avoid unbounded crash.log; rotate).
- Windows installer / portable release, bundled fonts and logo asset, default logo seeding.

## Validation strategy per subsystem

1. Unit tests for pure domain logic (this is where the old `FormatException` and splitter failures get regression coverage).
2. Integration tests with temp folders and a mock API server.
3. Compatibility check against a copy of real data (`mph-core inspect <dir>`), never writing to the real `%LOCALAPPDATA%` folder during tests.
4. Visual checks only after the rendering backend exists; until then rendering results are verified as geometry/scene values.

## Current status

- Subsystem 1: data model, persistence, slides, Bible parsing, render math, ribbon layout; `.mphbundle` export/import; VideoPsalm SQLite Bible import (bundled SQLite, read-only). Tests in `tests/core.rs` and `tests/features.rs`.
- Subsystem 2 (sync): `src/sync.rs` has device auth (`device.json`), pairing/unpair, token refresh with single-flight lock, GET/POST/PUT client, pull/merge/push rules, 409 conflict/duplicate errors, and a mock-server test. Desktop UI has Pair/Unpair, Sync now/Refresh now, Save write-through and a conflict dialog. Sync is manual plus Save write-through; the 60-second timer is not implemented.
- Subsystem 3 (rendering backend): GPU preview via egui; image and video backgrounds, aspect fit, brightness, transitions drawn in preview and projector viewport. Video uses the bundled `ffmpeg.exe` child process (`vendor/ffmpeg/ffmpeg.exe`, resolved by `src/bin/mph-projector/ffmpeg.rs`), never the system PATH copy. Golden image tests and projector-window video verification are not done.
- Subsystem 4 (desktop UI shell): custom Word-style ribbon, Text/Background/Help tabs, song library, editor, agenda panel in song and Bible workspaces, Bible reference and import, slide list, live preview, background import/delete, stage keys, projector window, pair/conflict dialogs, help text.
- Subsystem 5: `.mphbundle` backups and SQLite Bibles are implemented. Windows installer, background thumbnails, and crash log rotation are not started.
