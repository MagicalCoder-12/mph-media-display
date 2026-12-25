# Production release readiness

## Baseline

The Rust desktop shell and core are implemented. `cargo test --locked --offline` passed 39 tests on the current Windows workspace. Some tests can skip optional real-data and FFmpeg checks when their inputs are absent. `cargo fmt --all -- --check` reports formatting differences. Clippy with warnings denied fails on 11 diagnostics in the core. The repository has no commits yet and build output is untracked.

## P0 — Protect user data

1. Make library loading distinguish a missing file from unreadable or invalid JSON. Block saves after a failed load until recovery or an explicit new-library choice. Preserve the original and provide backup/recovery instructions. `store.rs` currently returns an empty library on any failure, and an existing test expects that behavior.
2. Replace the direct-write fallback in `LocalDataStore::save` with a Windows-tested atomic replacement and recoverable backups. Use unique temporary files, surface errors, and define recovery for library/agenda sidecar disagreement. Test interrupted writes, locked files, permission failures and concurrent instances.
3. Harden bundle import and export in `bundle.rs`. Limit decompressed sizes, entry counts and media sizes, validate entry names and supported formats, stream large files, and clean up partial imports. Write exports through a temporary file. Test malformed, oversized and incomplete archives.

## P1 — Reliable sync and projection

4. Fix sync error reporting and reconciliation. `push_songs` currently discards failed requests, and the UI replaces the song list with a background snapshot. Preserve failed operations for retry and reconcile by song ID and revision without replacing newer local edits. Serialize token refresh across clients using the latest persisted state. Propagate credential persistence errors, protect tokens with Windows credential storage where compatible, and reject insecure remote endpoints. Test offline, 401, rotation, 409, cancellation and concurrent saves.
5. Validate projection on real Windows multi-monitor setups, including mixed DPI, monitor disconnect, F2–F5, fullscreen, rapid navigation and long service sessions. Check Telugu shaping, font fallback, wrapping and preview/projector consistency against reference slides. Add repeatable visual regression fixtures.
6. FFmpeg is bundled as `vendor/ffmpeg/ffmpeg.exe` (GPLv3 notice in `vendor/ffmpeg/LICENSE.txt` and `THIRD_PARTY_NOTICES.txt`) and installed beside the app. Test missing/invalid videos, pause, loop, restart, end-of-file and child-process cleanup. Verify playback and resource usage during a long session.

## P2 — Release engineering

7. Add `.gitignore` for build output and local state, review the initial source/asset inventory, and establish a clean versioned baseline. Include font licenses and third-party notices. Confirm the package includes required assets and works outside the source tree.
8. Resolve formatting and Clippy diagnostics, then add Windows CI for formatting, Clippy, locked tests and a release build. Pin the supported Rust toolchain, audit dependencies and document accepted exceptions. Test a clean machine with no Rust installed.
9. Produce a portable ZIP or installer with version metadata, upgrade/uninstall behavior and checksums. Add bounded crash diagnostics and clear startup errors. Document data locations, backup/restore, pairing, FFmpeg setup and keyboard controls.

## Release gate

- All P0 and P1 acceptance tests pass with disposable copies of representative C# libraries and bundles.
- A clean Windows machine completes install, offline startup, song editing, Bible import, agenda navigation, projection, backup/restore and upgrade.
- Paired sync passes against a staging API with conflict and token-expiry scenarios.
- A real dual-display service rehearsal passes, including video and Telugu text.
- Release artifacts, licenses, checksums and rollback instructions are reviewed before publication.

Implement in order, keeping changes small and adding regression tests with each fix. No production data or live account should be used for destructive tests.
