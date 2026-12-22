# Existing application architecture (C# source)

Source inspected: `D:\programs\Apps\MPH_Projector` (the requested `MPH_Projector1` path does not exist; `MPH_Projector` is the only projector repo under `D:\programs\Apps`).

## Stack

- .NET 8 (`net8.0-windows`), `WinExe`, assembly name `MPHSongs`.
- WinForms UI + one WPF window family for video backgrounds (`VideoProjectorWindow`, `VideoPreviewSurface` hosted through `ElementHost`).
- No DI container, no MVVM, no automated tests. Only NuGet package: `Microsoft.Data.Sqlite` (read-only VideoPsalm Bible import).
- Single window `Form1`, split into 8 partial files that share all fields:
  - `Form1.cs` — fields, constructor, sync merge/push, slide engine, projector lifecycle, keyboard, formatting helpers
  - `Form1.Ribbon.cs` — header, ribbon tabs, status bar, formatting controls
  - `Form1.Workspace.cs` — song workspace, library/agenda/slide lists, preview panel, `LayoutSplit`
  - `Form1.Bible.cs` — Bible workspace, navigator, verse list, agenda panel, reference parsing, `ShowBibleVerses`
  - `Form1.Backgrounds.cs` — background library, import, watchers, preferences
  - `Form1.Crud.cs` — song save/delete, agenda operations, `Persist`, `PersistAgenda`
  - `Form1.Library.cs` — `.mphbundle` ZIP export/import
  - `Form1.Help.cs` — help tab and operator guide

## Supporting components

| Component | Role |
|---|---|
| `DataStore.cs` | All models + `LocalDataStore`: load/save JSON, agenda sidecar, background/logo import, Bible JSON/SQLite import |
| `PresentationTheme.cs` | Theme state, `StageMode`, `SlideCanvas` WinForms renderer, AutoFit font search |
| `SlideTransitions.cs` | Transition catalog, parser, reveal rectangle, diamond path |
| `ProjectorForm.cs` | Borderless topmost WinForms projector window; hosts a `SlideCanvas` |
| `VideoProjectorWindow.cs` | Borderless WPF projector used when a video background exists; `MediaElement` + `TextBlock` |
| `WpfTextTransition.cs` | WPF animation implementation of the same transitions |
| `AudiencePreviewControl.cs` | Operator preview: `SlideCanvas` for still backgrounds, WPF `VideoPreviewSurface` for video |
| `SongApiClient.cs` | HTTP client + DTOs for the Next.js API, pairing, token refresh (single-flight refresh lock), conflict/duplicate exceptions |
| `DeviceAuthStore.cs` | Saves device access/refresh tokens (`device.json`, keyed by base URL) |
| `SyncConfig.cs` | Loads/creates `%LOCALAPPDATA%\MPH Songs\syncconfig.json` (BaseUrl, legacy DesktopSecret) |
| `SongIdentity.cs` | Normalized title/lyrics comparison used by duplicate gate and sync |
| `AppTheme.cs` / `FluentIcons.cs` / `RibbonControl.cs` | Colors, spacing, GDI+ text measurement, programmatic icons, ribbon widgets |
| `BackgroundGallery.cs` / `GalleryDropdownForm.cs` / `ThumbnailHelper.cs` | Background thumbnail galleries and JPEG thumbnail cache |
| `BundledFonts.cs` | Four embedded Telugu fonts loaded as private GDI+ fonts and WPF pack URI families |
| `PairDeviceForm.cs` | Pairing code / device name dialog |
| `VerseListBox.cs` | ListBox with drag range selection |

Dead code (documented in `AGENTS.md`): `GalleryBrowserForm`, `RibbonControls.cs`, `BuildBibleLibraryPanel`, `BuildBibleEditorPanel`, `BuildAgendaPanel`, several legacy helpers, `SlideCanvas.DrawSlide`, `AppSyncPreferences.UseCloudSync`, `app.json` second write. `RibbonControls.cs` and `GalleryBrowserForm.cs` are not on any live path.

## State and data flow

```
LocalDataStore.Load()
  ├─ library.json  (AppData: Songs, Agenda, Bibles, Backgrounds, BackgroundPreferences, Sync)
  └─ agenda.json   (sidecar List<AgendaItem>; overrides embedded Agenda when valid)

Form1 fields: _library (List<Song>), _agenda, _bibles, _backgrounds, _theme (PresentationTheme)
              _slides (List<string>), _verseSlideIndexes (List<int>), _currentSlide
```

Editing flows through `Form1` fields and calls:
- `Persist()` -> `LocalDataStore.Save(_data)` writes `library.json.tmp` then replaces `library.json`. It also writes `app.json` (dead output, nobody reads it).
- `PersistAgenda()` -> `LocalDataStore.SaveAgenda(_agenda)` writes `agenda.json` via temp + replace.
- Background preferences are copied into `_data.BackgroundPreferences` and persisted by `SaveBackgroundPreferences()`.
- `SaveCurrentSong` saves locally first, then tries the API (write-through).
- Failed loads/saves are swallowed or shown in a message box; corrupt `library.json` silently becomes empty `AppData`.

## Disk layout

| Path | Content |
|---|---|
| `%LOCALAPPDATA%\MPH Songs\library.json` | Main library document |
| `%LOCALAPPDATA%\MPH Songs\agenda.json` | Agenda sidecar |
| `%LOCALAPPDATA%\MPH Songs\syncconfig.json` | API base URL + legacy desktop secret |
| `%LOCALAPPDATA%\MPH Songs\device.json` | Pairing tokens (via `DeviceAuthStore`) |
| `%LOCALAPPDATA%\MPH Songs\thumbCache\*.jpg` | Background thumbnails |
| `%LOCALAPPDATA%\MPH Songs\crash.log` | Unhandled exception log |
| `%APPDATA%\MPH_projector\images\|videos\|logos\` | Imported media |
| `%APPDATA%\MPH_projector\Bible\telugu.db` | Hardcoded auto-import path in `Form1.cs` |

## Cloud sync design

- REST only (`https://mph-songs.vercel.app` by default). No MongoDB driver. The `plans/` document about MongoDB was never implemented.
- Pull: `GET /api/songs`. Match by `SourceId`; unmatched local songs (`SourceId == null`) try normalized title then normalized lyrics; new remote songs are added; matched songs are overwritten only when `remote.source == "web"`.
- Push: desktop-owned songs with local changes -> `PUT /api/songs/{id}` with `expectedUpdatedAt`; unlinked local songs -> link by normalized title/lyrics or `POST /api/songs` (requires device Bearer token from pairing).
- Conflicts: server 409 -> `ConflictException` -> operator dialog (overwrite web / take web / keep editing). Duplicate 409 -> `DuplicateSongException`.
- Paired projectors delete linked songs through the authenticated desktop-delete endpoint. Unlinked songs are deleted locally.
- Startup pull: 3 attempts with 1s, 2s backoff. Periodic timer 60s. Manual Sync/Refresh buttons.
- Pairing: one-time code -> access token (15 min) + rotating refresh token (90 days), refresh serialized by a process-wide semaphore.

## Threading and lifetime rules

- UI thread owns all controls. `FileSystemWatcher` callbacks marshal via `BeginInvoke` with a 600 ms debounce timer; a 3 s poll timer repairs missing backgrounds.
- Background import runs on `Task.Run`; icons are generated per (icon, size, colour) into a 320-entry cache.
- `_updating` guards programmatic list/control changes so selection handlers do not treat them as user edits.
- Timers are stopped in `Dispose`.

## Known environment coupling

- Hardcoded Telugu Bible path contains the user name `ajith`.
- Settings are split between `%LOCALAPPDATA%` and `%APPDATA%`.
- WPF and WinForms render the same slide with different layout code, which is the main visual parity risk.
