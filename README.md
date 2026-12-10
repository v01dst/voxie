# Voxie

[![Release](https://img.shields.io/github/v/release/v01dst/voxie?style=flat-square&color=FF6B2C)](https://github.com/v01dst/voxie/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/v01dst/voxie/total?style=flat-square)](https://github.com/v01dst/voxie/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/v01dst/voxie/ci.yml?style=flat-square)](https://github.com/v01dst/voxie/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)

![Voxie home screen](docs/screenshot.png)

**Live voice transcription for Windows.** Press a hotkey anywhere, speak, and
the finalized text is typed right where your cursor is — powered by the
Gemini Live API (`gemini-3.5-transcribe-live`).

## Download

Grab the latest installer from
[Releases](https://github.com/v01dst/voxie/releases/latest)
(`Voxie_X.Y.Z_x64-setup.exe`), run it, then:

1. Open Voxie → **Settings** and paste a free Google AI Studio API key from
   [aistudio.google.com/apikey](https://aistudio.google.com/apikey)
   (stored encrypted with Windows DPAPI).
2. From any app, press **F9** and speak. (The hotkey is configurable.)

**Auto-updates:** Voxie checks GitHub Releases on startup and offers to
download, install, and restart into new versions automatically. You can also
check manually in Settings → *Check for updates*, or just grab the new
installer from Releases anytime.

## Features

- **Live streaming only** — PCM audio over WebSocket; only *finalized*
  transcript segments are typed into the focused app, interim text stays a
  preview in the UI.
- **Global dictation** in any app: browser, Word, Telegram, any text box.
- **Floating overlay pill** — live state without stealing focus.
- **File transcription** (MP3/WAV/M4A/OGG/WEBM/FLAC/MP4) with streaming
  preview, optional timestamps and speaker labels.
- **Local library** — every take and its audio stays on your PC
  (`%APPDATA%\com.voxie.transcribe\`), with playback, editing, search,
  bookmarks and TXT/MD/SRT export.
- **Resilient sessions** — auto-reconnects up to 3 times; if Live is
  unavailable, the recording is transcribed on stop.
- **Your keys stay yours** — microphone picker, language/dialect hints and
  custom vocabulary for recognition biasing.

## Build from source

Requirements: Rust (MSVC) + Visual Studio C++ Build Tools + WebView2
(preinstalled on Windows 11).

```powershell
# Portable binary
cargo build --release --manifest-path src-tauri/Cargo.toml

# Installer (or just push a vX.Y.Z tag and let GitHub Actions build it)
npx @tauri-apps/cli@^2 build
```

Releases are fully automated: push a `vX.Y.Z` tag and the
[Release workflow](.github/workflows/release.yml) builds the signed NSIS
installer and publishes it (plus the updater manifest) to GitHub Releases.

## Project layout

- `src-tauri/src/dictation.rs` — mic capture (cpal) + Gemini Live session + typing
- `src-tauri/src/api.rs` — file transcription & API-key testing
- `src-tauri/src/hook.rs` — global hotkey / mouse hooks
- `src-tauri/src/paste.rs` — typing/pasting at the cursor
- `ui/` — hand-written HTML/CSS/JS frontend (no build step)

## Contributing

Issues and PRs are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).
Be kind: [Code of Conduct](CODE_OF_CONDUCT.md) ·
Security reports: [SECURITY.md](SECURITY.md).

## License

MIT — see [LICENSE](LICENSE).
