# Changelog

All notable changes to Stint are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Stint uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-05

### Added
- Session widget: a small always-on-top circle showing how long the current session has been running, as a focus countdown, a break countdown, or work time colored by how productive the current app is. Click it for a menu to start or end focus sessions and breaks, pause tracking, or open Stint. Drag it anywhere; it remembers where you left it. Hide it from its menu, and bring it back from the tray menu or Settings.
- Breaks: start a 5–30 minute break from the widget. A break ends any running focus session and pauses tracking until you end it.
- The sidebar now shows how long the current work session has lasted, and an **End break** button during a break.

## [0.1.0] - 2026-12-01

First public release.

### Added
- Automatic tracking of the foreground app every 5 seconds, with away time (no keyboard or mouse input) excluded and sleep gaps detected.
- Focus sessions: auto-detected stretches of productive work, plus a manual focus timer.
- Automatic app categories (Coding, Design, Writing, Meetings, Communication, Browsing, Entertainment, and more), adjustable per app.
- Day view (timeline, hourly chart, top apps, category split, context switches) and week view (daily totals, focus time, productive share).
- Privacy controls: optional window titles (off by default), excluded apps, pause, automatic retention, CSV/JSON export, and one-click erase.
- Tray / menu bar icon, launch at login, and single-instance protection.
- Installers for macOS (universal), Windows (NSIS and MSI), and Linux (AppImage and .deb), published with SHA-256 checksums and GitHub build-provenance attestations.

[Unreleased]: https://github.com/Abdulllah-Rizwan/Stint/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/Abdulllah-Rizwan/Stint/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Abdulllah-Rizwan/Stint/releases/tag/v0.1.0
