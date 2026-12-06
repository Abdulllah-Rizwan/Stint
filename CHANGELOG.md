# Changelog

All notable changes to Stint are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Stint uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.3.0] - 2026-12-06

### Added
- **Automatic focus in the session widget.** While you work, the ring fills toward focus. Once you've done productive work for the minimum focus length, the widget turns blue and says FOCUS by itself, with no timer needed. After a long stretch without a break it turns amber and suggests one.
- **Nudges.** After a few minutes (3 by default) on Entertainment or Social Media apps and sites, a small card asks whether it's work. **Thanks for the nudge** dismisses it, and it asks again a minute later if you're still there. **Yes, it's work** leaves that app or site alone for the rest of the day. The same card suggests breaks after long sessions (90 min by default), marks the end of a focus timer, and welcomes you back from a break. It never takes keyboard focus from the app you're using.
- **Website recognition.** Time in a browser is split into well-known sites such as YouTube, Facebook, X, Reddit, GitHub, Stack Overflow, Google Docs or Gmail, so a distracting site counts as distracting. The tab title is only read in memory; just the site's name is stored. It can be turned off in Settings, and on macOS it needs Screen Recording permission.
- **Daily focus goal and streak** on the Today view (3 hours by default), with a ring for today's progress, a streak that rest days don't break, and today's distracting time. The Week view marks the goal on its chart and counts the days you met it.
- New **Coaching** section in Settings for the goal, nudges and break suggestions.

### Changed
- The session widget fades out and lets clicks through while a fullscreen app (a video, game or slideshow) is in front, and comes back afterwards. It can be turned off in Settings.
- A break whose time is up now ends by itself once you're back at the keyboard, so a forgotten break no longer leaves tracking paused for the rest of the day.
- The default minimum focus session length is now 15 minutes (was 25). Settings you've already saved keep their value.
- The sidebar shows when you're in focus or on a distracting app.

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

[Unreleased]: https://github.com/Abdulllah-Rizwan/Stint/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/Abdulllah-Rizwan/Stint/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Abdulllah-Rizwan/Stint/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Abdulllah-Rizwan/Stint/releases/tag/v0.1.0
