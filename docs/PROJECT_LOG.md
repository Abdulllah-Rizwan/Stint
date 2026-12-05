# Stint project log

A running record of decisions, state, and things to remember. Newest entries first.

---

## Current state (2026-12-05)

| | |
|---|---|
| **Latest release** | [v0.2.0](https://github.com/Abdulllah-Rizwan/Stint/releases/tag/v0.2.0), published 2026-12-05 and marked Latest (session widget and breaks) |
| **Repository** | https://github.com/Abdulllah-Rizwan/Stint (public, MIT) |
| **CI on `main`** | Green |
| **Installers** | macOS universal `.dmg`, Windows `.exe` and `.msi`, Linux `.deb` and `.AppImage`, all **unsigned** |
| **Tested by hand** | v0.1.0 Windows `.exe` installed 2026-12-01; results not recorded. **v0.2.0 not yet tested by hand** (see "Open items") |

---|---|
| **Latest release** | [v0.1.0](https://github.com/Abdulllah-Rizwan/Stint/releases/tag/v0.1.0), published 2026-12-01 and marked Latest |
| **Repository** | https://github.com/Abdulllah-Rizwan/Stint (public, MIT) |
| **CI on `main`** | Green |
| **Installers** | macOS universal `.dmg`, Windows `.exe` and `.msi`, Linux `.deb` and `.AppImage`, all **unsigned** |
| **Tested by hand** | Windows `.exe` installed 2026-12-01. Results not yet recorded (see "Open items") |

---

## 2026-12-05: Released v0.2.0

- [PR #12](https://github.com/Abdulllah-Rizwan/Stint/pull/12) (squash-merged as `38a4bc0`) bumped the version to 0.2.0 in `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock` and `tauri.conf.json`, and moved the changelog notes under `[0.2.0]`. `cargo metadata --locked` (no build needed) confirmed the lockfile is consistent.
- Tagged `v0.2.0` on `38a4bc0`. The [release run](https://github.com/Abdulllah-Rizwan/Stint/actions/runs/47543958051) passed all 10 jobs. `SHA256SUMS.txt` matches GitHub's recorded digest for all 6 installers.
- **Publishing mishap, fixed the same day:** `releases/edit/v0.2.0` does **not** open the workflow's draft. Drafts aren't attached to their tag until published, so that URL shows a blank form for a *new* release on the tag. Publishing it created an empty "v0.2.0" release with no assets. It was deleted (with approval) and the real draft (`releases/edit/untagged-…`) was published. Lesson added to "How to cut a release".

| File | Size |
|---|---|
| `Stint_0.2.0_universal.dmg` | 5.6 MB |
| `Stint_0.2.0_universal.app.tar.gz` | 5.5 MB |
| `Stint_0.2.0_x64-setup.exe` | 2.3 MB |
| `Stint_0.2.0_x64_en-US.msi` | 3.2 MB |
| `Stint_0.2.0_amd64.deb` | 3.2 MB |
| `Stint_0.2.0_amd64.AppImage` | 81.8 MB |

---

## 2026-12-05: Session widget ([PR #11](https://github.com/Abdulllah-Rizwan/Stint/pull/11), squash-merged as `a689b81`)

The problem: while Stint was running there was nothing on screen showing how long the current session had been going. It's now solved with a Rize-style floating widget.

- **Session widget** (`src-tauri/src/widget.rs`, `src/widget.*`): a 64 px transparent, always-on-top circle. It shows a focus countdown (blue, then green past the target), a break countdown (amber, then red past it), or the current work session (ring colored by productivity). Click or right-click opens a native menu: Start focus ▸ 25/50/90, End focus, Start break ▸ 5/10/15/30, End break, Pause/Resume, Open Stint, Hide widget. It can be dragged, and its position is saved and restored only if still on a screen.
- **Breaks**: new `breaks` table, **schema v2**. A break ends focus and pauses tracking; an active break survives restarts.
- **Work session** = activity up to now with no gap longer than the "Allowed interruption" setting, starting after the last break (`summary::session_start`). The sidebar shows it as well.
- `control.rs` holds pause/focus/break actions shared by commands, the tray and the widget. There is now a single app-level menu handler, because Tauri sends every menu event to every global listener. A `status-changed` event refreshes both windows.
- The widget has its own capability (`capabilities/widget.json`).
- Show/hide from the widget menu, the tray ("Show session widget") or Settings.
- No new crates. Since Tauri 2.12.1, macOS transparency doesn't need `macos-private-api`.
- CI passed first time on all 3 OSes. **Not yet tried in the real app**: this machine can't build. The widget page was checked in Chrome with a mocked Tauri bridge.

---

## 2026-12-01: From broken CI to first public release

### 1. Fixed the failing CI
The only failing job was **Dependency audit**, and it only failed on Dependabot PRs. Tests had been passing on all three platforms the whole time.

- **New security advisories** against two crates in `Cargo.lock`:
  - `cookie 0.18.2`, RUSTSEC-2026-0594 (private-cookie nonces can repeat after `fork()`). Bumped to 0.18.3.
  - `url 2.5.8`, RUSTSEC-2026-0592 (stack overflow on nested `blob:` URLs). Bumped to 2.5.9.
- **`rustsec/audit-check` couldn't write to Dependabot PRs.** It posts a check run using `GITHUB_TOKEN`, which is read-only on Dependabot PRs, so it failed with "Not Found" even when no advisories were found. Replaced it with a plain `cargo audit` step, pinned to 0.23.0.

Commit: `94c5c4f`.

### 2. Release readiness ([PR #9](https://github.com/Abdulllah-Rizwan/Stint/pull/9), squash-merged as `b9ea4fa`)

**Release pipeline (`.github/workflows/release.yml`)**
- Runs the full CI suite before building (`ci.yml` is reusable via `workflow_call`).
- Fails unless the tag matches the version in `package.json`, `src-tauri/Cargo.toml` **and** `src-tauri/tauri.conf.json`, and `CHANGELOG.md` has a section for that version. The release notes are taken from that section.
- Creates **one** draft release first; the three platform builds then upload into it. This stops parallel builds from creating duplicate releases. Re-runs reuse the same draft.
- macOS signing: Apple secrets are only exported when they're actually set, because Tauri fails on an empty `APPLE_CERTIFICATE`. Without a certificate the app is **ad-hoc signed**, so macOS says "unidentified developer" rather than "damaged".
- Release binaries are built without the Rust cache.
- Adds `SHA256SUMS.txt` and **build-provenance attestations** (Sigstore) for every installer.

**Dependencies**
- `actions/checkout` 7.0.1, `actions/setup-node` 7.1.0, `swatinem/rust-cache` 2.9.3, `tauri-apps/tauri-action` 1.0.0. None of tauri-action 1.0's breaking changes affect options we use.
- `@tauri-apps/cli` 2.12.6, matching the `tauri` 2.12 crates.
- `rust-version` corrected from **1.77 to 1.90**, the minimum the locked Tauri crates actually require.
- Dependabot groups all GitHub Actions updates into one weekly PR.

**Project files added**
- `CHANGELOG.md` (Keep a Changelog), `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1, adopted by reference).
- Issue forms (bug report, feature request). Blank issues are disabled and security reports go to private advisories.
- `.github/pull_request_template.md` and `.gitattributes` (LF line endings).
- README: badges, install steps for unsigned builds (including the macOS 15+ "Open Anyway" flow), download verification, and a release checklist. `SECURITY.md` updated to match.

### 3. GitHub repository settings (changed directly, not in git)
- **Private vulnerability reporting** turned **on**. `SECURITY.md` already pointed people to it, but it had been off.
- **Dependabot alerts** and **Dependabot security updates** turned on.
- **Ruleset "Protect main"**: blocks deletion and force-push, and requires these checks: `Test (ubuntu-22.04)`, `Test (macos-latest)`, `Test (windows-latest)`, `Frontend safety checks`, `Dependency audit`. Repo admins can bypass it.
- **Ruleset "Protect release tags"**: `v*` tags can't be deleted or moved. Repo admins can bypass it.
- Description and topics set. Wiki and Projects turned off. Head branches are deleted after merge.

### 4. Dependabot alert dismissed
- `glib 0.18.5`, GHSA-wrw7-89jp-8q8g / RUSTSEC-2024-0429 (unsound `VariantStrIter`). Dismissed as **tolerable risk**.
- It's a Linux-only transitive dependency pinned by Tauri's GTK3 stack (gtk-rs 0.18), so it can't be upgraded until Tauri moves off it. The affected API isn't used by Stint, tauri, wry, tao, tray-icon or muda.
- **Revisit when Tauri updates gtk-rs.**

### 5. Released v0.1.0
- Tagged `v0.1.0` on `b9ea4fa`. The [release run](https://github.com/Abdulllah-Rizwan/Stint/actions/runs/46690206521) passed all 10 jobs.
- Verified the macOS app was signed with identity `-` (ad-hoc), the checksums match GitHub's recorded file hashes, and the attestation was logged to Sigstore ([attestation](https://github.com/Abdulllah-Rizwan/Stint/attestations/74728235)).
- Published from the draft on 2026-12-01.

| File | Size |
|---|---|
| `Stint_0.1.0_universal.dmg` | 5.5 MB |
| `Stint_0.1.0_universal.app.tar.gz` | 5.4 MB |
| `Stint_0.1.0_x64-setup.exe` | 2.2 MB |
| `Stint_0.1.0_x64_en-US.msi` | 3.1 MB |
| `Stint_0.1.0_amd64.deb` | 3.1 MB |
| `Stint_0.1.0_amd64.AppImage` | 82 MB (bundles the Linux webview, which is normal) |

---

## How to cut a release

1. Set the new version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, then run `cargo check` in `src-tauri/` so `Cargo.lock` updates.
2. In `CHANGELOG.md`, move the `[Unreleased]` notes under a new `## [X.Y.Z] - YYYY-MM-DD` heading and update the compare links at the bottom.
3. Open a PR with those changes and merge it once CI is green.
4. Tag and push: `git tag -a vX.Y.Z -m "Stint vX.Y.Z" && git push origin vX.Y.Z`.
5. Wait for the Release workflow (about 12 minutes), then review the draft at https://github.com/Abdulllah-Rizwan/Stint/releases and click **Publish release**.
   - Open the draft from the releases list: its edit URL is `releases/edit/untagged-…`. **Don't** go to `releases/edit/vX.Y.Z`; before publishing, that URL shows a blank new-release form for the tag, and publishing it creates an empty release with no installers.
   - Afterwards, check that `releases/latest` lists all 7 files.

A tag with a hyphen, such as `v0.2.0-beta.1`, is automatically marked as a pre-release.

---

## Open items

- [ ] **Hand-test the session widget** (PR #11) on Windows and macOS. Check that the circle is transparent with no square border or shadow, that click opens the menu and drag moves the widget, that the position survives a restart, and that the widget doesn't steal focus at startup.

- [ ] **Record the results of the hand test of v0.1.0 on Windows**: does the tray icon appear, is time tracked while switching apps, and does the Today view show it?
- [ ] **Dependabot PR #6** (`active-win-pos-rs` 0.9 → 0.11) was deliberately deferred. It adds Wayland support on Linux (KDE and Hyprland), but brings in about 20 crates, including a beta `hyprland` crate and `kdotool`, which needs D-Bus. CI passed on it. Evaluate it for 0.2.0.
- [ ] **Code signing** (needs accounts you pay for):
  - macOS: an Apple Developer account ($99/year). Add these repo secrets: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, and for notarization `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`. The workflow picks them up automatically.
  - Windows: a code-signing certificate (or Azure Trusted Signing). This needs a small workflow change.
- [ ] Confirm Dependabot closed the superseded PRs #1–#4 and #8. Close any that are still open by hand.
- [ ] `glib` alert: revisit when Tauri moves to gtk-rs 0.20+.
- [ ] The app doesn't show its own version anywhere in the UI. Consider adding it to Settings, which would help with bug reports.

---

## Known quirks

- **This Windows machine can't build the Rust code locally.** Git Bash's `/usr/bin/link` shadows the MSVC `link.exe`, and the Visual Studio Build Tools aren't set up. Rely on CI for builds, or install the VS Build Tools ("Desktop development with C++") and build from a Developer PowerShell.
- `cargo audit` reports 7 unmaintained crates and 1 unsound one (`chrono`, `mach`, `proc-macro-error`, `zbus_names`, `zvariant*`, `glib`). These are warnings only, most come in through Tauri, and they don't fail CI.
- Pushing directly to `main` works for admins thanks to the bypass, but going through a PR keeps the required checks meaningful.
