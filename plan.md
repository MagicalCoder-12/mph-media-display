# Future work plan — MPH media display

Context: completed in this session (committed to `main`):
- Bundled `ffmpeg.exe` (FFmpeg 6.1.1 essentials, GPLv3) with license in `vendor/ffmpeg/LICENSE.txt` and `THIRD_PARTY_NOTICES.txt`; `src/bin/mph-projector/ffmpeg.rs` resolves only the bundled exe (no PATH / `MPH_FFMPEG`), installed beside the app by `installer/MPHMediaDisplay.wxs`. `scripts/fetch-ffmpeg.ps1` downloads the pinned, SHA-256-verified exe at build time (called from `build.rs` and `scripts/build-msi.ps1`) so no large binary is stored in Git.
- Finished the in-progress media search and OBS-style preview drag/resize in `src/bin/mph-projector/app.rs`, with `scale/offset_x/offset_y` per `BackgroundAsset` (`src/model.rs`, `src/store.rs`) and unit tests.
- Increased the Background ribbon `group_height` from 136 to 154 so the Video group's Pause / Restart / Loop controls fit below the buttons.

## Remaining requests from the user (in priority order)

### 1. Verify the Video ribbon controls are fully visible
- Increased `group_height` to `154.0` in `show_ribbon` (`src/bin/mph-projector/app.rs`); screenshot at 1360x860 confirms Pause, Restart and Loop are fully visible.
- Optionally re-check at narrower window widths and compact the video-control row if it clips there.

### 2. Clear search-result feedback for images and videos
- Current: `background_group_media` filters on `asset.name` / `asset.file_path`, shows `assets.len()` in the search row and a small "No matching images"/"No matching videos" label in the thumbnail scroll area and popup.
- Requested: when no photo or video matches the typed name, show clear **"No results found"** feedback; otherwise give feedback on search results (e.g. `3 of 36`, and a small `×` button to clear the search).
- Suggested implementation: compute `total = backgrounds with kind`; show `format!("{}/{}", assets.len(), total)` when searching; add `×` button in the search row when query is non-empty; show `"No results found"` in WARNING colour in both the gallery scroll area and the `▾` popup when `assets.is_empty() && !query.is_empty()`.

### 3. Reset button beside "Next" in the Live slide preview card
- Requested: a `Reset` button beside `Next ›` in `show_live_card`, **disabled** when the selected media has no changes, enabled only when that image/video has been moved or resized.
- Suggested implementation: add `has_media_transform_changes(&self) -> bool` checking the selected asset's `(scale, offset_x, offset_y)` against `(1.0, 0.0, 0.0)` with an epsilon; render via `ui.add_enabled(...)` (matching the existing Pause/Restart buttons); on click call the existing `reset_selected_media_transform()` which persists to `library.json`.

### 4. Freeze SVG button beside the "Live slide" title
- User confirmed: **hold the entire projector output** (slide, background, media transform, stage mode) while the preview continues to show edits; turning freeze off makes the projector resume the current live state immediately.
- Suggested implementation:
  - Add a snowflake/freeze vector icon to `Icon` in `src/bin/mph-projector/icons.rs` and its arm in `paint_icon`.
  - Add a `frozen: Option<FrozenFrame>` field to `ProjectorApp` (snapshot of slide text, format, background preferences, stage mode, background texture handle, logo handle, media transform) plus a `freeze_on: bool` toggle.
  - Use `ribbon_ui::icon_button(ui, Icon::Freeze, ..., self.freeze_on, 22.0)` next to the "Live slide" label in `show_live_card`.
  - In `projector_view`, render from the frozen snapshot when frozen; in `show_live_card`, always render the current state.
  - The projector is an immediate viewport (`ctx.show_viewport_immediate` in `update`), sharing the same `ProjectorApp`, so no cross-process/pixel capture is needed.

### Verification checklist when resuming
- `cargo fmt --all -- --check`, `cargo test --locked --offline` (verify bundled-ffmpeg tests still pass with PATH/MPH_FFMPEG cleared).
- Screenshot checks for ribbon and preview states: search with matches and no matches, reset enabled/disabled, freeze on/off.
- Rebuild MSI with `powershell -ExecutionPolicy Bypass -File .\scripts\build-msi.ps1 -Version <next>` and decompile with `wix msi decompile` to confirm `ffmpeg.exe` and its license are still included.

Note: `D:\MPHcam` (the separate MPH Cam webcam app) must remain untouched; all this work belongs to `D:\programs\Apps\MPH_Projector_rust`.
