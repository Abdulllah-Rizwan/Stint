# Changelog

All notable changes to Stint are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Stint uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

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

[Unreleased]: https://github.com/Abdulllah-Rizwan/Stint/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Abdulllah-Rizwan/Stint/releases/tag/v0.1.0
