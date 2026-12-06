# Stint

[![CI](https://github.com/Abdulllah-Rizwan/Stint/actions/workflows/ci.yml/badge.svg)](https://github.com/Abdulllah-Rizwan/Stint/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Abdulllah-Rizwan/Stint)](https://github.com/Abdulllah-Rizwan/Stint/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**A lightweight, private time and focus tracker for macOS and Windows (Linux too).**

Stint runs quietly in your menu bar or system tray and answers:

- **How long did I work today?** Active time, from your first to your last activity.
- **How long did my focus sessions last?** Detected automatically, or timed yourself with the focus timer.
- **Where did my time go?** Time per app and per category, an hour-by-hour breakdown, and a timeline of your day.
- **How was my week?** Daily totals, focus time, and productive share.

Everything stays on your computer. Stint has no account, no cloud, no telemetry, and makes no network requests.

![Today view](docs/screenshot-today.png)

## Features

| | |
|---|---|
| ⏱ **Automatic tracking** | Samples the foreground app every 5 seconds. Away time (no keyboard or mouse input) is excluded. |
| 🎯 **Focus sessions** | Auto-detected stretches of productive work (default: 15+ min, with interruptions under 5 min tolerated), plus a manual focus timer. |
| ⭕ **Session widget** | A small always-on-top circle shows your current session. While you work, its ring fills toward focus; once you're focused it turns blue on its own, and after a long stretch it turns amber to suggest a break. It also shows focus and break countdowns. Click it to start or end focus sessions and breaks, or to pause tracking. Drag it anywhere. It steps aside while a video, game or slideshow is fullscreen. |
| 🧭 **Nudges** | After a few minutes on a distracting app or site, a small card asks whether it's work. **Thanks for the nudge** sends you back (and it checks again a minute later if you stay); **Yes, it's work** leaves that site alone for the day. Cards also suggest breaks, mark the end of a focus timer, and welcome you back from a break. |
| 🔥 **Daily goal & streak** | Set a daily focus goal and keep a streak going. Days you don't work at all don't break it. |
| 🌐 **Websites** | Browser time is split into well-known sites (YouTube, Facebook, GitHub, Google Docs, ...), recognized from the tab title in memory. Only the site name is stored. |
| 🗂 **Categories** | Apps are categorized automatically (Coding, Design, Writing, Meetings, Communication, Browsing, Entertainment…). Fix any app with one click. |
| 📊 **Day & week views** | Timeline, hourly chart, top apps, category split, context-switch count. |
| 🔒 **Private by default** | Only app names (and the names of well-known sites) are recorded. Window titles are opt-in. Excluded-apps list, pause button, auto-delete, export, and one-click erase. |
| 🪶 **Lightweight** | Built with Tauri and Rust on the OS webview (no bundled Chromium): ~3 MB installer, ~7 MB app, about 2% of one CPU core while tracking. |

## Install

Download the latest installer from the [**Releases** page](https://github.com/Abdulllah-Rizwan/Stint/releases/latest):

- **macOS 11+:** `Stint_x.y.z_universal.dmg` (Apple Silicon and Intel)
- **Windows 10/11:** `Stint_x.y.z_x64-setup.exe` (or the `.msi`)
- **Linux:** `.AppImage` or `.deb`

> **Builds are not yet code-signed**, so your OS will warn you the first time:
> - **macOS:** open the app once, dismiss the warning, then go to **System Settings → Privacy & Security** and click **Open Anyway**.
> - **Windows:** SmartScreen shows "Windows protected your PC". Click **More info → Run anyway**.

### Verify your download

Every release includes `SHA256SUMS.txt` and a [build-provenance attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations) proving the file was built by this repository's release workflow:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing          # macOS: shasum -a 256 -c …
gh attestation verify Stint_0.1.0_x64-setup.exe --repo Abdulllah-Rizwan/Stint
```

Closing the window keeps Stint tracking in the tray / menu bar. Use **Quit Stint** from the tray menu to stop it.

The **session widget** (the timer circle) can be hidden from its own menu and brought back with **Show session widget** in the tray menu or in Settings.

### Platform notes

- **macOS:** app names need no special permission. Recognizing websites and **Record window titles** both need window titles, which macOS gates behind **Screen Recording** permission. Without it, Stint still tracks apps but sees your browser as one app. Stint never captures screen contents.
- **Windows:** no permissions needed.
- **Linux:** X11 sessions are supported. Wayland compositors generally don't let apps see the focused window, so tracking may not work there.

## How it measures

1. Every 5 s, Stint asks the OS which app is in front and how long since the last keyboard or mouse input.
2. If you've been idle longer than the **Away after** threshold (default 5 min), the current span is closed at the moment input stopped. Away time is never counted.
3. In a browser, the window title is checked (in memory) against a fixed list of well-known sites, and the time is recorded under the site's name instead, such as "YouTube".
4. Consecutive samples of the same app are merged into one span and written to a local SQLite database.
5. If the computer sleeps, the gap is detected and not counted.
6. The **current session** shown in the sidebar and the session widget is the run of activity up to now in which no gap exceeds the allowed interruption. A break always starts a new one. **Breaks** pause tracking until you end them, or until you're back at the keyboard after the break's time is up.
7. **Work time** is the sum of all spans. **Focus sessions** are runs of *productive*-category spans where no gap or non-productive interruption exceeds the allowed interruption, and that last at least the minimum session length. The session widget uses the same rule live: it turns blue the moment the current stretch qualifies.

Productivity per category is fixed: Coding, Design, Writing, Research, and Meetings are *productive*. Communication, Browsing, Utilities, and Other are *neutral*. Entertainment and Social Media are *distracting*. If you do real work in a browser, reassign it to *Research*.

## Build from source

Prerequisites: [Rust](https://rustup.rs) 1.90 or newer, Node.js 18+, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS (Xcode Command Line Tools on macOS, WebView2 + MSVC Build Tools on Windows).

```bash
npm install
npm run dev      # run in development mode
npm run build    # produce installers in src-tauri/target/release/bundle/
npm test         # run the Rust unit tests
```

To change the app icon, replace `src-tauri/icons/app-icon.png` (1024×1024) and run `npm run icons`.

### Releasing

1. Set the new version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` (then run `cargo check` to refresh `Cargo.lock`).
2. Move the `[Unreleased]` notes in `CHANGELOG.md` under a new version heading.
3. Commit, then tag and push: `git tag v0.2.0 && git push origin v0.2.0`.

The [release workflow](.github/workflows/release.yml) runs the full CI suite, checks that the tag matches every version field, and builds macOS (universal), Windows, and Linux installers. It then attaches them to a **draft** release together with `SHA256SUMS.txt` and provenance attestations. Review the draft and publish it. See the comments in the workflow for the code-signing secrets.

## Project layout

```
src/                 UI: plain HTML/CSS/JS, no framework, no third-party JS
src-tauri/
  src/tracker.rs     background sampler (foreground app + idle time)
  src/db.rs          SQLite schema and queries (parameterized only)
  src/summary.rs     totals, categories, focus-session detection
  src/categories.rs  category list + app-name heuristics
  src/commands.rs    IPC commands exposed to the UI (all inputs validated)
  src/control.rs     pause, focus and break actions shared by the UI, tray and widget
  src/widget.rs      the floating session widget window and its menu
  src/status.rs      live state: current app, session, focus run, breaks
  src/coach.rs       when to nudge (distractions, breaks, timers), as pure logic
  src/nudge.rs       the nudge card window, and the watcher that drives it
  src/fullscreen.rs  detects fullscreen apps so the widget can step aside
  src/sites.rs       recognizes well-known websites from browser titles
  src/export.rs      CSV / JSON export
  capabilities/      Tauri permissions: the UI may call only Stint's own commands
  tauri.conf.json    window, strict CSP, bundling
```

Your data lives in a single SQLite file:

| OS | Location |
|---|---|
| macOS | `~/Library/Application Support/app.stint.desktop/stint.sqlite3` |
| Windows | `%APPDATA%\app.stint.desktop\stint.sqlite3` |
| Linux | `~/.local/share/app.stint.desktop/stint.sqlite3` |

## Security & privacy

See [SECURITY.md](SECURITY.md) for the threat model, the hardening measures, and how to report a vulnerability.

## Contributing

Issues and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) first. Changes are tracked in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE)
