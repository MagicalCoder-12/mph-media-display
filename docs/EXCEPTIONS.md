# Runtime exceptions and root causes

Evidence: `%LOCALAPPDATA%\MPH Songs\crash.log` (53,954 bytes, last written 2026-11-03 20:07) and the current C# source.

The log groups into four distinct failures.

## 1. `FormatException` in `GoToReference` (most frequent)

Messages seen:

- `The input string 'Genesis' was not in a correct format.` (many)
- `The input string '' was not in a correct format.` (many)

Stack (current lines in the log):

```
System.Int32.Parse(String s)
ChurchProjector.Form1.GoToReference()  Form1.Bible.cs:355 / 356 / 357 / 358
ChurchProjector.Form1.TryLoadAgendaBibleReference(AgendaItem item)  Form1.Bible.cs:716 / 738
ChurchProjector.Form1.LoadAgendaItem(...)  Form1.Crud.cs:164 / 175
BuildBibleAgendaPanel handler  Form1.Bible.cs:79 / 80
ListBox.WndProc -> SelectedIndexChanged / DoubleClick
```

### Root cause

`TryLoadAgendaBibleReference` parses the agenda title, then calls `int.Parse` on parts that can be empty or non-numeric, and previously called `GoToReference` which parsed the reference box with `int.Parse` on regex/split groups. The failing values `'Genesis'` and `''` show that a book name or an empty string reached `int.Parse`. This happens when:

- An agenda item title has no valid `Chapter:Verse` part (for example a plain song title, `"Genesis"`, or a Bible item whose title lost its numbers), and the parser falls back to the whole title or an empty group.
- An item is selected in the Bible agenda list (single click or double click); every selection triggers the parse.
- The current code has a regex check (`^(?<book>.+?)\s+(?<chapter>\d+)...`) before parsing, which mitigates the historical trigger, but `int.Parse` is still used on regex groups without `TryParse`, and the parsing logic is duplicated in `GoToReference` and `TryLoadAgendaBibleReference`.

### Effect

`Application.ThreadException` catches it, writes the stack to `crash.log`, and shows WinForms' default unhandled-exception dialog or silently aborts the click. The selected agenda item never loads. Rapid selection produces repeated entries; the log shows the same failure dozens of times in one session.

### Fix direction

One parser returns a typed result (`Option<Reference>`), uses checked parsing, and both callers share it. Invalid titles fall through to the song loader instead of throwing. The Rust core implements this (`bible::parse_reference`, `bible::resolve_agenda_reference`) with tests for `"Genesis"`, `""`, overflow, and malformed ranges.

## 2. `MainException: SplitterDistance must be between Panel1MinSize and Width - Panel2MinSize` (startup crash)

Stack:

```
SplitContainer.set_SplitterDistance
SplitContainer.ApplyPanel2MinSize
ChurchProjector.Form1.BuildBibleWorkspace()  Form1.Bible.cs:21
ChurchProjector.Form1.BuildInterface()  Form1.Ribbon.cs:50
ChurchProjector.Form1..ctor()  Form1.cs:151
```

### Root cause

`BuildBibleWorkspace` created nested `SplitContainer`s (vertical columns, left stack, right stack) and set `SplitterDistance` / minimum panel sizes before the controls had a real size. WinForms validates `SplitterDistance` against the current width, which is 0 during construction, so it throws. The app failed during startup at least four times on the same day.

### Status and remaining risk

Current code no longer sets `SplitterDistance` directly in `BuildBibleWorkspace`; it calls `LayoutSplit`, which waits for `SizeChanged`/`HandleCreated` and checks `available >= 280` and `maximum >= minimum` before setting. That addresses the logged crash. The same pattern must be kept for any new split layout. Because the exception occurs in the `Form1` constructor, `Program.Main` catches it, logs `MainException`, and shows a startup error box.

## 3. `MainException: NullReferenceException` in `SetRibbonToggleState`

Stack:

```
ChurchProjector.Form1.SetRibbonToggleState(RibbonToggleButton button, Boolean on)  Form1.cs:722
ChurchProjector.Form1.UpdateTextEffectsButton()  Form1.cs:733
ChurchProjector.Form1..ctor()  Form1.cs:150
```

### Root cause

The constructor called `UpdateTextEffectsButton()` after `BuildInterface()`, but the button field or a ribbon child was still null in that revision (ribbon was being reworked; the stack mentions the old `RibbonToggleButton` type). The current `SetRibbonToggleState(Button ...)` has a null check and `UpdateTextEffectsButton` checks the field, so the current source avoids this crash. It shows the general hazard of constructor order in `Form1`: controls are created in `BuildInterface`, then immediately used by `Update*` helpers.

## 4. Silent failure classes found in the source (not in the log)

These do not throw to the user but hide failures:

| Location | Behaviour |
|---|---|
| `LocalDataStore.Load` | Catches every error and returns empty `AppData`; a corrupt `library.json` looks like an empty library and the next save can overwrite it |
| `LocalDataStore.Save` | `app.json` write is wrapped in `catch {}` |
| `ImportConfiguredTeluguBible` | Hardcoded user path + `catch {}`; silent skip on other machines |
| `Form1.Backgrounds` watchers setup | `catch {}` |
| Sync pull/push | Network errors swallowed or reduced to "Offline"; push failures silently leave `SourceId` null |
| `SaveCurrentSong` | Outer `catch {}` after local save |
| `LoadLogoImage` / `TryLoad` | Image load failures set null silently |
| `Program` crash handlers | Log to an unbounded `crash.log` and keep the app running in an unknown state |

## 5. Additional latent risks

- `RebuildSlides` assumes `_maxLines` and controls exist; constructor calls `LoadSong` after `BuildInterface`, but any earlier call would null-reference.
- `DataStore.SaveAgenda` can throw `IOException` if the sidecar replace fails; `PersistAgenda` shows a message box.
- `SlideCanvas` transition timer runs every 16 ms during transitions; it is disposed with the control, but stale timers after rapid slide changes are a possible source of flicker.
- `ToApiSong` sends dates as local/unspecified `DateTime`; contract compatibility depends on server parsing.
- `ImportLibrary` and `ExportLibrary` use temp folders without cleanup on failure in the export path (directory delete is skipped on exception).

## Rust port response

The Rust core removes these classes at the parser and persistence layers:

- No `unwrap`/`expect`/integer parse panic on user text; `parse_reference` returns `None`.
- `LocalDataStore::load` still falls back to empty on corrupt JSON to match the old behaviour, but the failure point is isolated and testable; a future change can back up the corrupt file instead of overwriting it.
- No hardcoded user paths (paths are injected through `StorePaths`).
- Rendering math is pure functions with unit tests, so splitter/layout-style exceptions cannot recur in the same way.
