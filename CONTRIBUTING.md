# Contributing to Voxie

Thanks for helping make Voxie better. This document is the source of truth for
how work lands in this repository. Please read it before opening an issue or PR.

## Getting set up

Requirements: Windows 10/11 (x64), [Rust](https://www.rust-lang.org/tools/install)
(MSVC toolchain), Visual Studio C++ Build Tools, WebView2 (preinstalled on
Windows 11), Node.js (for the Tauri CLI when bundling).

```powershell
git clone https://github.com/v01dst/voxie.git
cd voxie
cargo build --release --manifest-path src-tauri/Cargo.toml
# portable binary: src-tauri\target\release\voxie-transcribe.exe
```

The UI lives in `ui/` (plain HTML/CSS/JS, no build step). Opening
`ui/index.html` in a browser gives a demo preview with sample data.

Before you push, both must pass locally:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
node --check ui/app.js
```

## Branch rules (enforced)

`main` is protected:

- **No direct pushes to `main`.** Every change lands through a pull request.
- **CI must be green** (`check` job: JS syntax + `cargo check`) before merging.
- **PRs need a review conversation** — maintainers (and CI bots) may request
  changes; resolve every thread before merging. Squash-merge is the default.
- Admins can bypass only for emergencies (broken build, security fix). When in
  doubt, use a normal PR.

Branch naming (from `main`):

| Prefix | Use for | Example |
| --- | --- | --- |
| `feat/` | New features | `feat/mic-picker` |
| `fix/` | Bug fixes | `fix/timer-overflow` |
| `docs/` | Documentation only | `docs/readme-assets` |
| `chore/` | Tooling, deps, CI | `chore/bump-tauri` |
| `release/vX.Y.Z` | Release prep (maintainers) | `release/v0.3.0` |

Keep branches short-lived and focused: one issue, one PR. Rebase on `main`
instead of merging `main` into your branch.

## Pull request rules

- Fill in the PR template: **what** changed, **why**, and linked issue (`Fixes #NNN`).
- One concern per PR. Drive-by refactors belong in their own PR.
- Add a line to `CHANGELOG.md` under **[Unreleased]**.
- UI changes: attach a screenshot of the result.
- New settings must round-trip everywhere: `Settings` → `SettingsView` → settings
  UI → `collectSettings()` in `ui/app.js`.
- **Never commit secrets**: no API keys, no signing keys (`.updater-key.json`),
  no `.env` files. CI will reject or maintainers will ask you to remove them.
- UI copy rules: short, clear English in the UI; friendly Egyptian Arabic is
  welcome for error messages. No emoji in the UI.

Merging order of preference: green CI → addressed reviews → changelog updated →
squash merge → delete the branch.

## Issue rules

Issues are for bugs and concrete feature proposals only. Questions and ideas
go to [Discussions](https://github.com/v01dst/voxie/discussions).

Before filing:

1. **Search first** — check open *and closed* issues; duplicates get linked and closed.
2. **Use the template.** Blank issues are disabled so reports include the basics.
3. **One issue = one problem.** Don't bundle unrelated bugs or wishes.
4. **Include versions**: Voxie version, Windows version, the app you dictated into.
5. **Never paste your API key** (or full transcripts) into an issue. Redact them.

Bug reports need: what you did, what you expected, what actually happened
(including exact toast text), and your relevant settings (hotkey, model,
language, microphone). Feature requests need: the problem you're solving and
your proposed solution — "it would be cool if…" without a use case gets closed.

Labels maintainers use (you don't need to set them, but they help):

- `bug` — confirmed defect
- `enhancement` — feature request under consideration
- `good first issue` — scoped, starter-friendly
- `help wanted` — maintainer would love a PR here
- `needs-info` — waiting on the reporter; closed after 14 days of silence

## Releases (maintainers only)

Version bumps land via a `release/vX.Y.Z` PR (bump `src-tauri/Cargo.toml` +
`src-tauri/tauri.conf.json`, move Unreleased notes into the new version section).
After merging, tag it:

```powershell
git tag vX.Y.Z
git push origin vX.Y.Z
```

The [Release workflow](.github/workflows/release.yml) builds the signed NSIS
installer and publishes it to GitHub Releases with the updater manifest, so
installed copies update themselves. Never reuse or move an existing tag.

## Code style

- Rust: `cargo fmt` your changes before pushing; keep functions small and
  error messages user-friendly (they end up in toasts).
- JS/CSS: match the existing style in `ui/` (no framework, no build step,
  no external network requests — the app must work offline).
- Comments explain *why*, not *what*; keep them short.
