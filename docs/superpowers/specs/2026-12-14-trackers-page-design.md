# Trackers page redesign (design)

Date: 2026-12-14. Requested by Dan. Size: small change (no new backend tables).

## Intent
The trackers list should stay scannable as more packs are added (zodiac, leveling, Coral Island), deleting should not be a special case, and creating a tracker should be quick.

## Goals
1. Group trackers per game, in sections.
2. Delete any tracker, from a per-row "⋯" actions menu (not a direct button).
3. Show each tracker's completion visually, as a small ring.
4. New tracker form opens in a modal; empty name falls back to the pack name.
5. Fix the Add pack button hover (turns transparent).

## Non-goals
- No tracker rename, duplicate or archive (the menu leaves room for them later).
- No change to the tracker page, packs page layout or pack file format.
- No database migration.

## Approaches
Only one sensible way: the data needed is already present (`percentDone` on `TrackerSummary`; `game` on `PackSummary`; `DialogShell` exists). Alternatives (storing game on the tracker, or a progress bar) were rejected: storing game duplicates pack data and goes stale; Dan picked a ring over a bar for scanning.

## Design
**Grouping.** Frontend only. Join `trackers` with `listPacks()` by `packId` to get the game. One section per game, header = game name + tracker count, games in alphabetical order, trackers within a game in the existing order. Trackers with a missing pack form a "Pack missing" section at the top (below the existing banners); clicking such a row keeps today's behaviour (goes to the banner's action).

**Row.** Ring (about 28px, mint arc, percent number or tick when 100%, "done" state solid) on the left; name and the existing meta line (variants count) in the middle; "⋯" button on the right. Ring has an aria-label ("34 percent done"). The percent text stays in the meta line for accessibility. Kanban and variants trackers use the same ring. Null `percentDone` shows as 0.

**Actions menu.** "⋯" button opens a small dropdown (Delete, danger colour). Closes on Escape, outside click, and after choosing. Keyboard: Enter/Space opens, arrows move, focus returns to the button. Delete keeps the existing confirm step ("Delete X? Its progress is gone for good."), then refreshes. Replaces the current direct "Delete tracker" button for missing-pack rows.

**New tracker modal.** Same form fields (pack, variants) inside `DialogShell`, with Cancel and Create tracker in the footer; Escape and Cancel close it. Name becomes optional with the placeholder "Defaults to the pack name". Blank or whitespace-only name is replaced by the selected pack's name at create time, in the frontend (no backend change; the name is still trimmed). Duplicate names are allowed. After create, navigate to the new tracker as today.

**Add pack hover.** Likely cause: the webview drops the `color-mix()` hover declaration, so the generic hover rule wins. Confirm by checking computed styles, then replace `color-mix` hover colours with a plain token (`--hm-accent-hover`) in `app.css`, used by the Packs page, `DialogShell` and the global submit button. Add a test or check that the primary button has a non-transparent hover background.

## Testing
Vitest: grouping helper (games, missing section, ordering), ring percent/aria, menu open/close/delete-confirm, modal create with empty name uses pack name, whitespace name too.

## Left to the builder
Exact ring size and stroke, menu positioning, section header styling (follow `design.md` tokens).
