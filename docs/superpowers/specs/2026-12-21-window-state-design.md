# Remember window position, size and fullscreen state

## Intent
Hermes always opens as an 800×600 window wherever the system puts it. When the user reopens the app, it should come back the way they left it: position, size, maximised and fullscreen.

## Goals / non-goals
- Goal: restore size, maximised and fullscreen state everywhere; restore position wherever the platform allows it.
- Non-goal: working around Wayland's rule that apps can't place their own windows. On Wayland, position is up to the compositor. `GDK_BACKEND=x11` restores positioning but may look blurry on scaled displays, so it stays a manual opt-in.
- Anti-goal: a visible flash at 800×600 before the window jumps to its saved state.

## Approaches
- **Chosen: `tauri-plugin-window-state`** (official Tauri plugin). It saves state when the app closes and restores it at launch, and it already handles saved positions on monitors that are no longer connected.
- Hand-rolled save/restore in `lib.rs`: rejected, because it means handling the same edge cases again for no gain.

## Design
- Add `tauri-plugin-window-state = "2"` to `src-tauri/Cargo.toml` and register it in `lib.rs`.
- In `tauri.conf.json`, set the `main` window to `"visible": false`. The plugin's restore shows it again, which avoids the flash.
- Keep 800×600 as the size for the very first launch (no saved state yet).
- Add a capability permission only if the frontend needs one. Restoring happens in Rust, so none is expected.

## Known limitation (accepted)
If the app is closed while fullscreen, the plugin saves the whole screen as the window's normal size. It reopens fullscreen, but leaving fullscreen then fills the screen instead of returning to the earlier size. Accepted on 2026-12-21: Hermes has no fullscreen toggle, and the GNOME fullscreen shortcut is unbound by default, so this rarely comes up.

## Left to the builder
- Make sure the window still appears on first launch, when there's no saved state and the config says hidden.
