# Window State Persistence Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Reopen Hermes with the window position, size, maximised and fullscreen state it had when it was closed.

**Architecture:** Register the official `tauri-plugin-window-state`. It saves state on exit. The `main` window starts hidden. `setup` restores the saved state explicitly, then shows the window, so it appears on first launch (no saved state) too.

**Tech Stack:** Tauri 2, Rust, `tauri-plugin-window-state` 2.

**Spec:** `docs/superpowers/specs/2026-12-21-window-state-design.md`

## Global Constraints

- First-launch size stays 800×600 (`tauri.conf.json`).
- No visible flash at 800×600 before restoring: the window is `"visible": false` in config.
- No Wayland workaround in code. Position on Wayland is up to the compositor.
- Run `cargo fmt` in `src-tauri` before every commit.

## Review Focus

- First launch with no saved state: the window must still appear (covered by explicit `show()` after restore, Task 1 step 4).
- Saved position on a monitor that's since been unplugged: the window must open somewhere visible (the plugin handles this; check by reading the plugin's behaviour, no test needed).
- Closing while fullscreen or maximised, then reopening: it comes back fullscreen or maximised, with the un-maximised size kept for later (manual check, step 5).
- The app is killed rather than closed: the last saved state from before still loads, with no crash on a missing or partial state file (the plugin ignores bad files).
- The `VISIBLE` flag must not be restored by the plugin. If a hidden state were saved, the app would open invisibly.

---

### Task 1: Persist and restore window state

**Files:**
- Modify: `src-tauri/Cargo.toml` (dependencies)
- Modify: `src-tauri/src/lib.rs` (builder plugins and `setup`)
- Modify: `src-tauri/tauri.conf.json` (`app.windows[0]`)

**Interfaces:**
- Consumes: none.
- Produces: none (no frontend API; no capability permission needed).

- [ ] **Step 1: Add the dependency** `tauri-plugin-window-state = "2"` to `[dependencies]` in `src-tauri/Cargo.toml`.

- [ ] **Step 2: Hide the window at startup.** In `tauri.conf.json`, add `"label": "main"` and `"visible": false` to the window entry, and keep `width: 800` and `height: 600`.

- [ ] **Step 3: Register the plugin** in `lib.rs`:
  `.plugin(tauri_plugin_window_state::Builder::default().with_state_flags(flags).skip_initial_state("main").build())`
  where `flags = StateFlags::all() - StateFlags::VISIBLE`. `skip_initial_state` stops the plugin's automatic restore, so `setup` controls the order.

- [ ] **Step 4: Restore, then show, in `setup`.** At the start of the `setup` closure, get `app.get_webview_window("main")`. Call `window.restore_state(flags)` (from `tauri_plugin_window_state::WindowExt`) and log any error with `eprintln!` instead of failing. Then call `window.show()`. Define the flags once (for example a `fn window_state_flags() -> StateFlags`) so steps 3 and 4 share them.

- [ ] **Step 5: Verify by hand**

Run: `cd src-tauri && cargo fmt && cargo clippy --all-targets && cargo test`
Expected: clean, all tests pass.

Then delete any old state file (`~/.config/com.kit.hermes/.window-state.json`) and run `bun run tauri dev`. Check each of these:
1. With no state file, the window appears at 800×600.
2. Resize it and close. On relaunch it has the same size.
3. Maximise and close. On relaunch it's maximised, and un-maximising returns to the earlier size.
4. Go fullscreen (F11 or the window manager) and close. On relaunch it's fullscreen.
5. Under `GDK_BACKEND=x11 bun run tauri dev`, move the window and close. On relaunch it's in the same position. (Under native Wayland, position isn't expected to restore.)

- [ ] **Step 6: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/lib.rs src-tauri/tauri.conf.json
git commit -m "feat: remember window position, size and fullscreen state"
```
