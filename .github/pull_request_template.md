## What and why

<!-- What does this change, and what problem does it solve? Link the issue if there is one (e.g. "Fixes #12"). -->

## Checklist

- [ ] `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/`
- [ ] I ran the app (`npm run dev`) and checked the screens I touched in light and dark mode
- [ ] No new network access, telemetry, or newly collected data (see [CONTRIBUTING.md](../CONTRIBUTING.md))
- [ ] New IPC commands validate their arguments and are listed in `build.rs` and `capabilities/main.json`
- [ ] New Rust dependencies are justified below
- [ ] User-facing changes are noted under `[Unreleased]` in `CHANGELOG.md`
