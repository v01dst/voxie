# Voxie

[![Release](https://img.shields.io/github/v/release/v01dst/voxie?style=flat-square&color=FF6B2C)](https://github.com/v01dst/voxie/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/v01dst/voxie/total?style=flat-square)](https://github.com/v01dst/voxie/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/v01dst/voxie/ci.yml?style=flat-square)](https://github.com/v01dst/voxie/actions)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg?style=flat-square)](LICENSE)

![Voxie home screen, captured from the app](docs/screenshot.png)

**Live voice transcription for Windows.** Press a hotkey anywhere, speak, and the
finalized text is typed right where your cursor is — powered by the Gemini Live
API (`gemini-3.5-transcribe-live`). _اتكلم في أي حتة · النص يوصلك_

---

## Download

1. Get the latest installer: **[Releases](https://github.com/v01dst/voxie/releases/latest)**
   (`Voxie_X.Y.Z_x64-setup.exe`) and run it.
2. Open Voxie → **Settings** and paste a free Google AI Studio API key from
   [aistudio.google.com/apikey](https://aistudio.google.com/apikey).
   It is stored encrypted on your PC with Windows DPAPI — it never leaves your machine.
3. Press **F9** in any app and start speaking. (Hotkey, microphone, language and
   models are all configurable in Settings.)

### Auto-updates

Voxie checks GitHub Releases on startup. When a new version exists it offers to
download, install and restart — signed updates only. You can also check manually
in **Settings → Check for updates**, or download any release at any time.

## Features

- **Live streaming transcription** — audio streams over WebSocket; only finalized
  segments are typed into the focused app, interim text is preview-only, so no
  half-corrected words land in your documents.
- **Works everywhere** — browser, Word, Telegram, any text box. A floating pill
  shows Listening / Transcribing / Done without stealing focus.
- **Resilient sessions** — buffers audio while connecting, auto-reconnects up to
  3 times if the stream drops, and always keeps the recording: if Live is
  unavailable your take is transcribed on stop.
- **File transcription** — drop in MP3 / WAV / M4A / OGG / WEBM / FLAC / MP4 files
  with live partial preview, optional `[mm:ss]` timestamps and speaker labels.
- **Local library** — every take and its original audio stays on your PC
  (`%APPDATA%\com.voxie.transcribe\`): playback with speed control, inline editing,
  search, bookmarks, and TXT / MD / SRT export.
- **Recognition tuning** — microphone picker, per-language hints (including Arabic
  dialects) and custom vocabulary biasing for names and technical terms.

## How it works

```
F9 ──► mic capture ──► Gemini Live API ──► finalized text ──► typed at your cursor
                      (WebSocket, PCM 16kHz)   └─► saved to your local library
```

Only the finished sentence is typed. The speculative (interim) transcript you see
in Voxie's Live view is never sent to the other app.

## Build from source

Requirements: Windows 10/11 (x64), Rust (MSVC), Visual Studio C++ Build Tools,
WebView2 (preinstalled on Windows 11), Node.js (only for the Tauri CLI).

```powershell
git clone https://github.com/v01dst/voxie.git
cd voxie

# Portable binary
cargo build --release --manifest-path src-tauri/Cargo.toml
# -> src-tauri\target\release\voxie-transcribe.exe

# NSIS installer (same thing CI builds on every release tag)
npx @tauri-apps/cli@^2 build
```

The frontend in `ui/` is plain HTML/CSS/JS with no build step — open
`ui/index.html` in a browser to preview it (demo data, no backend needed).

## Releases

Maintainers publish by pushing a version tag — CI takes it from there:

```powershell
# bump version in src-tauri/Cargo.toml + src-tauri/tauri.conf.json, update CHANGELOG.md
git tag v0.2.1
git push origin v0.2.1
```

GitHub Actions builds the signed installer, publishes the GitHub Release
(installer + signature + `latest.json`), and every installed copy updates itself.

## Project layout

| Path | What |
| --- | --- |
| `src-tauri/src/dictation.rs` | Mic capture (cpal) + Gemini Live session + typing |
| `src-tauri/src/api.rs` | File transcription, Files API upload, key testing |
| `src-tauri/src/hook.rs` | Global hotkey / side-button hooks |
| `src-tauri/src/paste.rs` | Typing & clipboard paste at the cursor |
| `src-tauri/src/settings.rs` | Settings + DPAPI-encrypted API key |
| `ui/` | Frontend (home, live view, library, transcript, settings) |
| `brand/`, `BRAND.md` | Logo, mascot, colors, fonts |

## Contributing

Issues and pull requests are welcome. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) first — it covers setup, branch rules,
PR requirements and how issues should be filed.
Be kind: [Code of Conduct](CODE_OF_CONDUCT.md) ·
Security reports (please don't open a public issue): [SECURITY.md](SECURITY.md).

## License

Licensed under the [Apache License 2.0](LICENSE). You may use, modify and
redistribute Voxie — including commercially — under the terms of that license,
with attribution and without warranty. **Your API key and your recordings stay
yours:** Voxie is local-first; audio only goes to Google's API for transcription
when you dictate or transcribe a file.
