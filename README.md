# MPH Projector — Rust port

## MPH media display 1.0.8

Build the Windows desktop application with `cargo build --release --locked --bin mph-media-display`.
The executable is written to `target/release/mph-media-display.exe`.
Release binaries are distributed as GitHub release assets. Build outputs and local credentials are excluded from Git.

For a Windows installer, install the .NET SDK and run `./scripts/build-msi.ps1` from PowerShell. The script builds an x64 MSI in `target/release`. Installation creates Start menu and desktop shortcuts and supports removal through Windows Installed Apps. Administrator permission is required.

The Projector Beam icon is stored in `assets/app-icon.svg`, `assets/app-icon.png`, and `assets/app-icon.ico`. The Windows executable and MSI both embed the ICO. To regenerate the raster assets, install Pillow and resvg-py and run `python scripts/build-icon.py`.

Help contains **Check for updates** and a setting for automatic checks on startup. Updates are read from the latest stable GitHub release. The app downloads the matching x64 MSI after approval, verifies its GitHub SHA-256 digest, and opens Windows Installer. Save changes and close the projector before installing. Release assets must use the name `mph-media-display-VERSION-x64.msi`.

Manual library sync displays an animated progress overlay. Help > **Sync history** shows the most recent 100 sync results and the number of pending song saves. Saves are queued locally when the website is unavailable or the device is unpaired. Paired devices retry queued saves approximately once a minute while the app is open. Conflicts pause retries and show both versions for review. The queue and history are stored beside the local library in `sync-outbox.json` and `sync-history.json`.

The project’s original code is licensed under MIT. Third-party code and fonts retain their own licenses, recorded in `THIRD_PARTY_NOTICES.txt` and `licenses/`. The MPH logo is included for branding and is subject to its owner’s rights. Imported songs and Bible translations retain their respective rights.

To refresh dependency notices after updating dependencies, fetch the Windows target with `cargo fetch --locked --target x86_64-pc-windows-msvc` and run `python scripts/generate-third-party-notices.py`. Review any missing notices before publishing.

After a successful website sync, the local library keeps songs found on the website and one copy of each complete lyric. Before removing local songs, the app saves a `library-before-cleanup-*.json` backup beside the library. Repeated lines within a song are preserved. Image and video imports reject identical file contents, including renamed files.

Rust core and native desktop shell for the Windows church projector (source app: `D:\programs\Apps\MPH_Projector`, C#/.NET 8 WinForms + WPF).

## Status

### Desktop shell (`mph-projector`)

Native egui/eframe window with a rebuilt Word-style ribbon:

- Tabs: **Text**, **Background**, **Help**, plus **Song library / Bible** workspace switch
- Responsive ribbon groups that wrap to a second row on narrow windows instead of clipping
- Custom vector icons, toggle states, hover/press feedback, accent underline and group captions
- Text ribbon: clipboard, max lines, AutoFit, font family/size, bold/italic/underline/shadow, colour, alignment, spacing, colour presets, animation and duration
- Background ribbon: colour presets, image/video import/delete, video Pause/Restart/Loop controls, brightness and aspect ratio
- Video backgrounds play in the preview and projector through the bundled `ffmpeg.exe` (FFmpeg 6.1.1 essentials, GPLv3), shipped beside the app in the installer. No system FFmpeg installation or `MPH_FFMPEG` setting is needed; the app never uses FFmpeg from PATH. The binary is fetched during the build by `scripts/fetch-ffmpeg.ps1` (SHA-256 verified) and is not committed to Git.
- Song library with search, sort, title/lyrics editing and Save, plus write-through sync for paired computers and a conflict dialog
- Custom title bar: app name, stage keys F2-F5 and the window buttons in one row (drag it to move the window, double-click to maximize)
- Service agenda in the Song library panel: add song, update, remove, move up/down, load an item, save/import `.mphagenda` or JSON
- Bible workspace with reference navigation, book and chapter browser, "Add verse" to the agenda, and JSON / VideoPsalm SQLite `.db` Bible import
- Cloud sync: pair with a website code, unpair, Sync now / Refresh now; device tokens live in `device.json` next to `syncconfig.json`
- Help > Export/Import moves the whole library in a `.mphbundle` ZIP with media copies
- Bundled Telugu fonts and optional Segoe UI, so Telugu lyrics render in the preview
- Stage keys F2/F3/F4, F5 projector window, slide/verse keyboard navigation
- F3 toggles text hiding on its own: switching backgrounds, videos or slides never re-enables the text, and the frozen projector output keeps your hide-text choice
- Freezing holds the slide, layout, stage and media position/size on the projector while you keep editing in the preview; a playing video continues to play live on the projector even while frozen, and unfreezing resumes the live output

Sync is started by Save write-through, Sync now, or Refresh now. It does not run on a 60-second timer yet.

Run:

```bash
cargo run --bin mph-projector
```

Useful flags:

```bash
cargo run --bin mph-projector -- --data-dir <folder>        # read another local data folder
cargo run --bin mph-projector -- --tab background           # start on a ribbon tab
cargo run --bin mph-projector -- --workspace bible          # start in the Bible workspace
cargo run --bin mph-projector -- --size 1100x720            # start with a fixed window size
cargo run --bin mph-projector -- --screenshot <file.png>    # render one frame, save PNG, exit
```

### Core library (`mph_core`)

- Data models and JSON persistence compatible with the C# app (`library.json`, `agenda.json`, `syncconfig.json`, `device.json`, background/logo folders)
- Song identity rules (`SongIdentity.cs`)
- Slide engine (lyrics to slides, AutoFit wrapping, verse navigation, Bible slides)
- Bible reference parser and agenda reference resolver (no panic on bad input)
- Render math (aspect fit, cover, text area, AutoFit font search, brightness overlay, transitions)
- Ribbon tab/group layout model with wrapping
- `.mphbundle` export/import (ZIP with `library.json` and `media/` copies), compatible with the C# app
- VideoPsalm SQLite Bible import (`configuration` + `words`, read-only, via bundled SQLite)
- Sync client and merge helpers: pull/merge/push rules, pairing, refresh-token rotation, 409 conflict and duplicate handling
- CLI: `cargo run --bin mph-core -- inspect [local_data_dir]` (read-only summary)

### Optimisations in this build

- Library load runs on a background thread; the window and ribbon show a loading state instead of blocking
- Bible book lookup normalises only when the book name changes, removing one allocation per verse from 31k-verse scans
- App caches lowercase titles for sorting/search and caches the current slide deck
- Preview only requests repaints while a transition is animating or a load is pending

See `docs/` for the analysis and the full implementation plan.

## Build and test

```bash
cargo test
cargo build --release
cargo run --bin mph-core -- inspect
```

## Docs

- `docs/ARCHITECTURE.md` — existing C# application architecture
- `docs/FEATURES.md` — feature and workflow inventory
- `docs/RENDERING.md` — rendering pipeline
- `docs/EXCEPTIONS.md` — runtime exceptions and root causes
- `docs/RUST_PLAN.md` — Rust implementation plan and subsystem status
