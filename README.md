# Tauri + SvelteKit + TypeScript

This template should help get you started developing with Tauri, SvelteKit and TypeScript in Vite.

## Recommended IDE Setup

[VS Code](https://code.visualstudio.com/) + [Svelte](https://marketplace.visualstudio.com/items?itemName=svelte.svelte-vscode) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer).

## Releasing

Hermes updates itself from GitHub releases. Pushing a version tag builds,
signs and publishes everything; installed copies then offer the update the
next time they start (AppImage and Windows; .deb/.rpm users get a link to
download it).

1. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`
   (and add a fresh `## [Unreleased]` above it if you like). That section is
   the release description and what users see in the update prompt.
2. Set the version to `X.Y.Z` in `src-tauri/tauri.conf.json`,
   `src-tauri/Cargo.toml` and `package.json`.
3. Commit, then `git tag vX.Y.Z && git push origin vX.Y.Z`.

CI stops before building if the tag, the three versions and the changelog
don't agree. You can run the same check locally:
`bun scripts/release-notes.ts vX.Y.Z`.

### One-time setup: the update signing key

Updates are signed so installed copies only accept builds made by you.

1. Generate a key pair, with a password:
   `bun tauri signer generate -w ~/.tauri/hermes.key`
2. In the GitHub repo, under Settings → Secrets and variables → Actions, add
   `TAURI_SIGNING_PRIVATE_KEY` (the contents of `~/.tauri/hermes.key`) and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. Put the public key (the contents of `~/.tauri/hermes.key.pub`) in
   `src-tauri/tauri.conf.json` as `plugins.updater.pubkey`, replacing
   `REPLACE_WITH_PUBKEY`, and commit it.
4. **Back up the private key and its password.** If they're lost, installed
   copies can't verify any new version and everyone has to reinstall by hand.

Local release builds now need the key too. Either export the two variables
above, or build without update artifacts:
`bun run tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'`.
