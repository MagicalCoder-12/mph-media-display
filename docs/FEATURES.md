# Features and workflows

## 1. Startup

1. `Program.Main` installs crash handlers and opens `Form1`.
2. Load `library.json` + `agenda.json`. If there are no songs, insert three default songs and save.
3. Normalize song metadata: empty owner -> `app`, language -> Telugu/English/Hindi/Other, tags normalized, owner `app` gets `Church`, fix missing dates.
4. Auto-import the hardcoded Telugu Bible SQLite DB if present and not yet imported.
5. Ensure the default logo exists in `%APPDATA%\MPH_projector\logos`.
6. Discover background files, restore preferences, load logo, build UI, start watchers.
7. Fire-and-forget cloud pull; start 60 s sync timer and 1 s clock.
8. Load the first song.

## 2. Song library workspace

- Library list with debounced search (150 ms) on title and lyrics; sort by alphabetical, recent, oldest; `N songs` counter.
- List updates by diffing (keep selection and scroll).
- New song, Save song, and Delete with confirmation. Linked songs require an active website pairing for deletion.
- Metadata: title, subtitle, language, choir practice, Good Friday, Christmas, tags (Church fixed for app songs, Youth, SundaySchool).
- Rich lyrics editor: edits rebuild slides immediately.
- Add current song to agenda; it stores a lyric snapshot so later library edits do not change the queued item.
- Duplicate gate on save: normalized title or normalized lyrics match against another song -> warning, no save.
- Save writes locally first, then `POST` (new) or `PUT` with `expectedUpdatedAt` (existing). Conflicts show a three-way dialog; duplicates from the server show a warning.

## 3. Slide workflow

- Lyrics split on blank lines into verses; lines split on newlines; each verse chunked into slides of at most `_maxLines` lines (ribbon control, 1-12).
- AutoFit option: wrap long lines to width 1080 using GDI+ text measurement, then shrink font at render time to fit the text area (never enlarge past chosen size).
- Slide list shows `1   text`, `2   text`, ...; selecting a row projects it.
- Status shows verse/page numbers.
- Formatting ribbon: font family (installed + 4 bundled Telugu fonts), font size, bold, italic, underline, shadow, text colour, highlight, alignment (left/centre/right/justify), line spacing, AutoFit, clear formatting, cut/copy/paste, text transitions (catalog in `SlideTransitions.cs`).
- Transitions replay on slide change in WinForms preview/projector and WPF video projector.

## 4. Service agenda

- Ordered list of songs and Bible passages. Each item: `Id`, optional `SongId`, `Title`, `LyricsSnapshot`.
- Add, remove, update selected, move up/down; agenda edits debounce-persist (350 ms) to `agenda.json`.
- Selecting an agenda item loads it. On the Bible tab, titles that look like `Reference (Translation)` try to resolve as a Bible passage first; otherwise load as song.
- Save agenda to file / import agenda from a JSON file (replace or append), accessible from the Bible agenda panel.
- Two list widgets mirror the same agenda (song workspace and Bible workspace).

## 5. Bible workspace

- Translations stored in `library.json` (`BibleTranslation` with `Verses`).
- Create, rename, delete translation; create/edit/delete verse; import JSON Bible; import SQLite VideoPsalm DB; reject encrypted `.vpc`.
- Navigator: books in canonical order then unknown books alphabetically, chapters, filtered verse list (drag range selection).
- Reference box accepts `John 3:16` and `Psalm 23:1-6`; selects matching verses and previews them.
- Preview/projection: one verse per slide: `Text`, blank line, `Reference (Translation)`; ForceAutoFit on.
- Add selected verses to agenda as one item `Reference (Translation)` with a lyrics snapshot.
- Arrow keys move between verses while the verse list is focused.

## 6. Projection and stage control

- F5 / button opens or closes the projector on the second screen if present, else primary.
- WinForms `ProjectorForm` for solid/image backgrounds; WPF `VideoProjectorWindow` when the selected background is a video file.
- Borderless, topmost, not in taskbar, resized to the target screen and on DPI change.
- Esc closes projector; arrow keys in projector navigate slides; F5 toggles.
- Stage modes (toggle with same key): F2 black, F3 background only (hide text), F4 logo, default live slide.
- Stage actions apply to projection and preview.
- Brightness slider (0-100, 50 neutral) overlays black/white.
- Aspect ratio presets including `Current`, plus custom `w:h`.
- Video background loop/play-once, preview play/pause, seek, restart controls.

## 7. Backgrounds and branding

- Import images (`.jpg .jpeg .png .bmp .gif`) and videos (`.mp4 .wmv .avi .mov .m4v`), copied into `%APPDATA%\MPH_projector`; duplicate names are skipped.
- Thumbnail gallery strip and dropdown picker; select, delete, open folder.
- `FileSystemWatcher` + debounce + 3 s poll keep the library in sync with the folder.
- Solid background colour picker; church logo import or default `Assets/Logo.jpg`.

## 8. Library bundles

- Export `.mphbundle`: ZIP with `library.json` + `media/` copies of backgrounds and logo.
- Import: replaces songs, Bibles, agenda, backgrounds and preferences; media re-imported into local folders.

## 9. Cloud sync and pairing

- Automatic pull at startup and every 60 s, plus Sync now / Refresh now buttons.
- Pair device with a code from the website admin; tokens stored locally; unpair revokes server-side and clears local tokens.
- Status indicator: Synced / Paired / Offline / Unpaired with details.

## 10. Keyboard summary

| Key | Action |
|---|---|
| Up/Down/Left/Right, PageUp/PageDown | Previous/next slide |
| Ctrl+PageUp / Ctrl+PageDown | Previous/next verse (Text tab) |
| 1-9 (top row or numpad) | Jump to verse (Text tab) |
| F2 / F3 / F4 | Toggle black / background only / logo stage |
| F5 | Open or close projector |
| Esc | Close projector window |

## 11. Help

Help tab shows the operator guide text (`Form1.Help.cs`) and a Refresh now button.
