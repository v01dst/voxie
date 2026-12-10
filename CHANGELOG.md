# Changelog

All notable changes to Voxie are documented here. This project follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- License changed from MIT to **Apache License 2.0**.
- `main` is now a protected branch: changes land via PR with green CI.
- GitHub Discussions enabled for questions; issue templates now require
  expected-vs-actual behavior.

## [0.2.0] — 2026-12-10

### Added

- **Live streaming transcription** via the Gemini Live API
  (`gemini-3.5-transcribe-live`): finalized text is typed into the focused app
  as you speak; interim text shows as a preview only.
- New light editorial UI ("Voxie" identity): paper background, pixel wordmark,
  glass-floral hero, Live/Library/Transcript views, floating overlay pill.
- Microphone picker, custom vocabulary biasing for live transcription.
- Auto-reconnect (up to 3 attempts) when the Live session drops; recording is
  always kept and file-transcribed on stop if Live is unavailable.
- **In-app auto-updates**: the app checks GitHub Releases on startup
  (Settings → "Check for updates" for a manual check), downloads signed
  updates, installs, and restarts.

### Changed

- Removed the chat/assistant UI — Voxie is now focused purely on transcription.
- Renamed from OXEvo to **Voxie** (same data folder, history kept).

### Fixed

- Dictation timer showed absurd values after syncing restored sessions.
- Live endpoint updated to the current v1beta API (`realtimeInput.audio`
  instead of the deprecated `mediaChunks`).
