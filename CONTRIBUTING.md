# Contributing to Voxie

Thanks for helping make Voxie better!

## Getting set up

Requirements:

- Windows 10/11 (x64)
- [Rust](https://www.rust-lang.org/tools/install) (MSVC toolchain)
- Visual Studio C++ Build Tools ("Desktop development with C++")
- WebView2 Runtime (preinstalled on Windows 11)

Clone and build:

```powershell
git clone https://github.com/v01dst/voxie.git
cd voxie
cargo build --release --manifest-path src-tauri/Cargo.toml
# portable binary: src-tauri\target\release\voxie-transcribe.exe
```

Run in dev mode (hot reload of the Rust side needs a restart):

```powershell
cd src-tauri
cargo tauri dev   # requires the Tauri CLI, or use `cargo run`
```

The UI lives in `ui/` (plain HTML/CSS/JS, no build step). Opening
`ui/index.html` in a browser shows a demo preview with sample data.

## Ground rules

- **Keep PRs focused.** One feature or fix per PR; describe what changed and why.
- **Build must pass:** `cargo check --manifest-path src-tauri/Cargo.toml` and
  `node --check ui/app.js` should both succeed.
- **UICopy:** short, clear English in the UI; friendly Egyptian Arabic is fine
  for error messages.
- **New settings** must round-trip through `Settings`, `SettingsView`, the
  settings UI, and `collectSettings()` in `ui/app.js`.
- **Don't commit secrets** — API keys, signing keys, or `.env` files. The
  updater signing private key lives only in GitHub Secrets.

## Releases

Maintainers cut releases by pushing a version tag (`vX.Y.Z`). GitHub Actions
builds the signed NSIS installer and publishes it to Releases together with
the updater manifest (`latest.json`), so installed apps update themselves.
Please update `CHANGELOG.md` with your change under "Unreleased".

## Reporting bugs

Use the bug report template and include: Windows version, Voxie version,
your hotkey/mode settings, what you said vs. what appeared, and any toast
error text. Never paste your API key into an issue!
