# UI update plan

## Text size

- Extend the font-size choices through 200, keeping existing sizes and adding 112, 128, 144, 160, 176, 192 and 200.
- Update increase/decrease navigation to use the same list. Verify preview, projector scaling and AutoFit at 200, including Telugu text and long slides.

## Service agenda

- Remove the agenda panel from Song library and restore its space to song search and browsing.
- Place the shared agenda panel in the Bible workspace. Keep selection, reorder, remove, update, import and export available there. Preserve existing agenda data and support both song and verse entries.
- Keep Add verse in Bible. Provide an Add song action from the song editor if needed to retain the current workflow without displaying the agenda there.

## Application name

- Use the exact display name `MPH media display` in the header, native window title, projector title and user-facing help. Keep the supplied header logo.
- Preserve existing data directory names, file formats and sync identifiers for compatibility.

## Background media gallery

- Replace the Image and Video dropdowns in the Background ribbon with separate thumbnail grids matching the reference. Show two rows where space permits, with scrolling for additional media and a clear selection outline.
- Decode image thumbnails at small sizes and cache them by file path and modification time. Generate a representative video frame using FFmpeg in background work, cache it, and show a video placeholder when decoding fails or FFmpeg is unavailable.
- Select a tile to apply the background immediately. Retain Clear, Import, Delete and video playback controls. Show filenames in tooltips and provide keyboard selection and accessible labels.
- Handle empty folders, missing files, imports, deletes and window resizing. Avoid starting video playback for every thumbnail.

## Verification

- Test size limits and stepping, agenda visibility and persistence, and gallery selection and cache invalidation.
- Check the ribbon at narrow and wide window sizes, with mixed media and missing FFmpeg. Verify that preview and projector show the selected background.
- Run formatting, tests and a Windows release build, then inspect the UI interactively.
