# Automatic updates, released from a tag

## Intent
Today, a new Hermes version reaches users only if they notice it and download it by hand. The goal: the owner writes the changelog once, commits it with the version bump, tags, pushes — and installed copies of Hermes offer the update themselves, showing what changed, and restart into the new version.

## Goals / non-goals / anti-goals
- Goal: pushing a `v*` tag builds, signs (updater signature) and **publishes** a GitHub release with everything the Tauri updater needs. No manual step after the push.
- Goal: at startup, if a newer version exists, Hermes shows a prompt with the version, that version's changelog, a link to the full release notes, and **Later** / **Update & restart**.
- Goal: the changelog is written once, in `CHANGELOG.md`, and reused for both the GitHub release description and the in-app prompt.
- Non-goal: Windows Authenticode code signing (no paid certificate; SmartScreen's "unknown publisher" warning on first install stays).
- Non-goal: self-update for .deb / .rpm installs. Those users update by hand; only the AppImage (Linux) and the Windows installers self-update.
- Non-goal: periodic re-checks while the app is running, or a "check for updates" menu item.
- Anti-goal: a release whose tag, app version and changelog disagree. CI must fail instead of publishing.
- Anti-goal: an update check that gets in the way — offline, GitHub down, or no update must be silent.

## Constraints
- Repo is public (`github.com/KitAmbraid/hermes`), so release assets are fetchable anonymously.
- The version lives in three files: `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json`.
- `CHANGELOG.md` uses Keep a Changelog headings: `## [Unreleased]`, then `## [0.3.0] - 2026-12-14`, etc.
- Existing workflow: `.github/workflows/build.yml`, Linux (ubuntu-22.04) + Windows matrix, draft release via `softprops/action-gh-release`.
- Copies already installed (0.3.0 and earlier) have no updater. The first release with the updater must be installed by hand once; every release after that updates itself.

## Approaches (for getting the changelog into the prompt)
- **Chosen: C — changelog written in `CHANGELOG.md` before tagging.** CI extracts the section for the tagged version and uses it both as the release description and as the `notes` field of the updater manifest (`latest.json`). The app gets the notes with the update; no extra request. Picked because it means writing the changelog once, in the repo, committed with the version bump.
- A — keep the draft release, write notes in its description, and a second workflow on `release: published` copies them into `latest.json`. Rejected: keeps a manual step and two places for notes.
- B — app fetches the release description from the GitHub API when an update is found. Rejected: extra network call, 60 req/hour unauthenticated limit, and still needs the manual draft step.

## Design

### Release flow (owner's side)
1. Rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` (add a fresh empty `[Unreleased]` above if wanted), bump the version in the three files, commit.
2. `git tag vX.Y.Z && git push --tags`.
3. CI builds, signs, publishes. Done.

### One-time setup (owner, documented in README)
- Generate the updater key pair: `bun tauri signer generate -w ~/.tauri/hermes.key` (with a password).
- Add repo secrets `TAURI_SIGNING_PRIVATE_KEY` (file contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
- Put the public key in `tauri.conf.json` (`plugins.updater.pubkey`).
- Back up the private key. If it's lost, installed copies can never verify another update and users must reinstall by hand.

### CI (`.github/workflows/build.yml`, still on `push: tags: ["v*"]`)
- **Preflight job** (runs first, fails fast):
  - Tag `vX.Y.Z` must equal the version in all three files.
  - `CHANGELOG.md` must have a `## [X.Y.Z]` section with non-empty content; extract it (heading line excluded, up to the next `## ` heading) as the release notes, exposed as a job output.
  - The extraction is a small script (`scripts/release-notes.ts`, run with bun) with vitest tests: finds the section, stops at the next `## `, errors on missing/empty section, ignores `[Unreleased]`.
- **Build matrix** (Linux, Windows): build with `TAURI_SIGNING_PRIVATE_KEY[_PASSWORD]` in the env and `bundle.createUpdaterArtifacts: true`, so the AppImage and Windows installers get `.sig` files.
- **Release**: publish the release (not a draft) titled `Hermes vX.Y.Z`, with body = extracted notes, attaching all packages (AppImage, deb, rpm, msi, NSIS exe), the `.sig` files, and a `latest.json` whose `version` is `X.Y.Z`, `notes` is the extracted notes, `pub_date` is the build time, and `platforms` has `linux-x86_64` (AppImage) and `windows-x86_64` (NSIS installer) with their signatures and download URLs.
- Recommended: `tauri-apps/tauri-action`, which builds, uploads, and generates/merges `latest.json` across matrix jobs, with `releaseBody` from the preflight output and `releaseDraft: false`. Hand-assembling `latest.json` in a final job is an acceptable alternative.

### App
- Add `tauri-plugin-updater` and `tauri-plugin-process` (Rust + `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process`), register both in `lib.rs`.
- `tauri.conf.json`:
  - `bundle.createUpdaterArtifacts: true`
  - `plugins.updater.pubkey`: the public key
  - `plugins.updater.endpoints`: `["https://github.com/KitAmbraid/hermes/releases/latest/download/latest.json"]`
  - `plugins.updater.windows.installMode: "passive"` (progress bar, no clicks)
- Capability `default.json`: add `updater:default` and `process:allow-restart`.
- **Check**: once, at startup, from the root layout, only in production builds (`import.meta.env.PROD`). Any error (offline, 404, bad manifest) is logged to the console and nothing is shown.
- **Prompt** (`UpdateDialog.svelte`, built on `DialogShell`):

  ```
  ┌─ Update available ─────────────────────────┐
  │ Hermes 0.4.0 is out (you have 0.3.0).      │
  │                                            │
  │ ### Breaking changes                       │
  │ - Pack files: groups are steps of …        │
  │ ### Added                                  │
  │ - Collapsible groups …                     │
  │                  (scrolls if long)         │
  │ Full release notes ↗                       │
  │                                            │
  │              [ Later ]  [ Update & restart ]│
  └────────────────────────────────────────────┘
  ```
  - Notes are Markdown, rendered as Markdown with raw HTML escaped (not executed). If `notes` is empty, only the link shows.
  - "Full release notes" opens `https://github.com/KitAmbraid/hermes/releases/tag/vX.Y.Z` in the browser via the opener plugin.
  - **Later** / Escape: close; ask again next launch.
  - **.deb / .rpm installs** (decided by the owner): same prompt with the changelog, but the primary button reads **Download** and opens the release page in the browser instead of installing. The app learns how it was installed from a small Rust command (e.g. via `tauri::utils::platform::bundle_type()`). `latest.json` must **not** contain `linux-x86_64-deb` / `linux-x86_64-rpm` entries (filter them out if `tauri-action` adds them), so these installs can never self-update; they still read `version` and `notes` through the `linux-x86_64` entry.
  - **Update & restart**: buttons disable, a progress bar shows download progress (`downloadAndInstall` events). Then `relaunch()`. On Windows the passive installer closes and relaunches the app itself. On failure: show the error in the dialog, re-enable the buttons so the user can retry or choose Later.

## Calls made by Claude (correct if wrong)
- No draft release anymore; the tag publishes directly (follows from "tag, push and I'm done").
- One check at startup, silent on failure, never in dev builds.
- `latest.json` has `windows-x86_64-nsis` and `windows-x86_64-msi` entries (plus `windows-x86_64` → NSIS as the fallback), so each Windows install updates with the installer it came from and doesn't end up with two entries in Windows' installed apps.
- Release notes extraction is a tested bun script rather than inline shell.
- Markdown rendering with HTML escaped, rather than showing raw text.

## Left to the builder
- tauri-action vs. hand-built `latest.json`; avoid a race between the two matrix jobs creating the release (e.g. create it in the preflight/first job).
- Which Markdown renderer (small dependency such as `marked`, configured to escape HTML).
- Tests for the update dialog (mocked updater: shows notes, Later closes, progress, error state).
- A CHANGELOG/README note on the release flow and the one-time key setup.
