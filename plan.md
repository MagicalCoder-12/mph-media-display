# Future work plan — MPH media display

## Completed
- Bundled `ffmpeg.exe` (FFmpeg 6.1.1 essentials, GPLv3) with license in `vendor/ffmpeg/LICENSE.txt` and `THIRD_PARTY_NOTICES.txt`; `src/bin/mph-projector/ffmpeg.rs` resolves only the bundled exe (no PATH / `MPH_FFMPEG`), installed beside the app by `installer/MPHMediaDisplay.wxs`. `scripts/fetch-ffmpeg.ps1` downloads the pinned, SHA-256-verified exe at build time (called from `build.rs` and `scripts/build-msi.ps1`) so no large binary is stored in Git.
- Finished media search and OBS-style preview drag/resize in `src/bin/mph-projector/app.rs`, with `scale/offset_x/offset_y` per `BackgroundAsset` (`src/model.rs`, `src/store.rs`) and unit tests.
- Background ribbon `group_height` raised to `154.0` so Video Pause / Restart / Loop controls are fully visible (verified by screenshot).
- **Open folder** button in the Image/Video `▾` dropdown opens `images/` or `videos/` in Explorer (`open_media_folder`), creating the folder if needed.
- **Search feedback:** `3/36` result count while searching, `×` clear-search button, and "No results found" in the thumbnail gallery and dropdown popup.
- **Reset button** beside `Next ›` in the Live slide card, disabled unless the selected media has been moved or resized (`has_media_transform_changes`), calling `reset_selected_media_transform()`.
- **Freeze SVG button** (snowflake `Icon::Freeze`) beside "Live slide": holds slide, format, preferences, stage, image background and media transform (`FrozenFrame`) in `projector_view` while the preview continues to show edits; a playing video keeps streaming live frames to the projector during freeze, and clicking again resumes live output.

## Remaining / optional polish
- Check Video group controls at narrower window widths (below ~1100 px); if they clip, compact the video-control row height.
- Interactive/manual QA on a second PC with the installed MSI: verify Open folder path, search with no matches, Reset enable/disable after drag, and Freeze on/off with both image and video backgrounds.
- **1.0.8:** F3 (hide text) is now a persistent preference (`BackgroundPreferences::hide_text`) that no longer resets on background change; `paint_slide_canvas` previews and freezes honour it. Freeze pauses the video decoder (`VideoPlayer::set_paused`) instead of the freeze path killing it, and resumes on unfreeze. Reset on the Live card now switches the selected background to None so editing never mutates the frozen preview.)

## Verification checklist
- `cargo fmt --all -- --check`, `cargo test --locked --offline` (bundled-ffmpeg tests pass with PATH/MPH_FFMPEG cleared).
- Screenshot checks: `--screenshot <file.png> --tab background` for ribbon and Live slide card states.
- Rebuild MSI with `scripts/build-msi.ps1` and decompile with `wix msi decompile` to confirm `ffmpeg.exe` and its license are included.

Note: `D:\MPHcam` (the separate MPH Cam webcam app) must remain untouched; all this work belongs to `D:\programs\Apps\MPH_Projector_rust`.
