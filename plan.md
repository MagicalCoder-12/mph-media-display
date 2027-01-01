# Future work plan — MPH media display

## Completed
- Bundled `ffmpeg.exe` (FFmpeg 6.1.1 essentials, GPLv3) with license in `vendor/ffmpeg/LICENSE.txt` and `THIRD_PARTY_NOTICES.txt`; `src/bin/mph-projector/ffmpeg.rs` resolves only the bundled exe (no PATH / `MPH_FFMPEG`), installed beside the app by `installer/MPHMediaDisplay.wxs`. `scripts/fetch-ffmpeg.ps1` downloads the pinned, SHA-256-verified exe at build time (called from `build.rs` and `scripts/build-msi.ps1`) so no large binary is stored in Git.
- Media search and OBS-style preview drag/resize in `src/bin/mph-projector/app.rs`, with `scale/offset_x/offset_y` per `BackgroundAsset` (`src/model.rs`, `src/store.rs`).
- Background ribbon `group_height` raised to `154.0` so Video Pause / Restart / Loop controls are fully visible.
- **Open folder** button in the Image/Video `▾` dropdown opens `images/` or `videos/` in Explorer.
- **Search feedback:** `matched/total` count, `×` clear-search button, "No results found" in gallery and dropdown.
- **Reset button** beside `Next ›`, disabled unless selected media was moved/resized.
- **Freeze SVG button** beside "Live slide": holds slide, layout, stage, image background and media transform in `projector_view`; a playing video keeps streaming live frames while frozen.
- **F3 hide-text** toggle independent of stage mode, preserved in frozen output.
- **Bible workspace redesign** (matches VideoPsalm-style reference): Service agenda + reference + colour-coded books/chapters/verses on the left; full wrapped verse text list above the Live slide preview on the right; media control bar (Pause, Restart, Loop, media type) above the preview.
- **Multi-verse selection & agenda ranges:** click, Shift-click or drag across verse rows to select multiple verses; `+ Add verses` / `Add to agenda` creates one agenda item with a compact range title like `Luke 1:1-4 (TELV-BSI)` and a snapshot of all selected verses, which loads back as consecutive slides via `resolve_agenda_reference`.

## Not yet released
- Version in `Cargo.toml` is `1.0.8`; user asked **not to publish 1.0.8 yet** until remaining features are included.

- **New F3 logo** `assets/f3-logo.jpg` (from `E:\2026logo\New_logo.jpeg`), used for the header logo and F3 logo screen.
- **Collapse headers/ribbon:** chevron button at the right of the title bar and `Ctrl+F1` toggle the ribbon panel.

## Optional polish / remaining QA
- Verify drag selection on a touchpad/touch screen and when scrolling a long chapter.
- Check the Bible workspace at narrower window widths (below ~1100 px).
- Interactive QA on a second PC with the installed MSI (video playback while frozen, multi-verse agenda round-trip, Open folder path).
- When ready to publish, bump version if needed, build MSI (`scripts/build-msi.ps1`) and release assets.

## Verification checklist
- `cargo fmt --all -- --check`, `cargo test --locked --offline` (including bundled-ffmpeg and `bible_title_tests`).
- Screenshots: `--screenshot <file.png> --tab background` and `--workspace bible --size 1360x860`.
- Decompile MSI with `wix msi decompile` to confirm `ffmpeg.exe` and its license are included.

Note: `D:\MPHcam` (the separate MPH Cam webcam app) must remain untouched; all this work belongs to `D:\programs\Apps\MPH_Projector_rust`.
