# Trackers Page Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Group trackers per game, add a per-row actions menu with Delete, show completion as a ring, move New tracker into a modal with an optional name, and fix the Add pack hover.

**Architecture:** Frontend only. Pure helpers (`trackerGroups.ts`, `trackerName.ts`) hold the logic; three small components (`ProgressRing`, `TrackerMenu`, plus the reworked `NewTrackerDialog` on `DialogShell`) are composed in `src/routes/+page.svelte`. No backend or migration change.

**Tech Stack:** Svelte 5 (runes), SvelteKit, vitest + @testing-library/svelte, bun (`bun run test`, `bun run check`).

**Spec:** `docs/superpowers/specs/2026-12-14-trackers-page-design.md` (copy of `2026-12-14-trackers-page-design.md` in this folder).

## Global Constraints

- Styling uses the `--hm-*` tokens from `src/app.css`; no new colours except the new `--hm-accent-hover`.
- Missing-pack trackers go in a "Pack missing" section at the top, below the banners; clicking such a row keeps today's behaviour (runs the banner's action).
- Games sorted alphabetically; trackers keep the order `listTrackers()` returns.
- Delete keeps the confirm text: `Delete ${name}? Its progress is gone for good.`
- Blank or whitespace-only name becomes the pack's name; duplicates allowed; no backend change.
- Ring has an `aria-label` like `34 percent done`; the percent stays in the meta line text.
- Menu: closes on Escape, outside click and after choosing; focus returns to the "⋯" button.

## Review Focus

- A game with a single tracker still gets a header (count "1").
- No trackers at all: no stray section headers.
- `percentDone` is `null` (missing pack) or out of range: ring shows 0 / clamps to 0–100.
- A non-missing tracker whose pack is absent from `listPacks()` (load race): goes under the game "Other", not lost.
- Name made of spaces only, or a very long tracker name: falls back to pack name / truncates with ellipsis, no layout break.
- Cancelling the delete confirm leaves the tracker in place.

---

### Task 1: Grouping and name helpers

**Files:**
- Create: `src/lib/trackerGroups.ts`, `src/lib/trackerGroups.test.ts`, `src/lib/trackerName.ts`, `src/lib/trackerName.test.ts`

**Interfaces:**
- Produces:
  - `groupTrackers(trackers: TrackerSummary[], packs: PackSummary[]): { missing: TrackerSummary[]; games: { game: string; trackers: TrackerSummary[] }[] }`
  - `resolveTrackerName(name: string, packName: string): string` (trim; empty → packName)

- [ ] **Step 1: Write failing tests**

`trackerGroups.test.ts` (use a `tracker(id, packId, extra?)` factory like `trackerMeta.test.ts`):
- `groups by game alphabetically`: packs z→"Final Fantasy XIV", r→"Diablo II"; trackers in order [t1(z), t2(r), t3(z)] → `games` is `[{game:"Diablo II", trackers:[t2]}, {game:"Final Fantasy XIV", trackers:[t1,t3]}]`.
- `missing-pack trackers are separate`: tracker with `packMissing: true, packType: null` appears only in `missing`.
- `unknown pack goes to Other`: non-missing tracker, packId not in packs → game `"Other"`.
- `no trackers`: `{ missing: [], games: [] }`.

`trackerName.test.ts`: `"  My run "` → `"My run"`; `""` and `"   "` with pack `"Zodiac Weapons"` → `"Zodiac Weapons"`.

- [ ] **Step 2: Run to verify failure**

Run: `bun run vitest run src/lib/trackerGroups.test.ts src/lib/trackerName.test.ts`
Expected: FAIL (modules not found).

- [ ] **Step 3: Implement both helpers** with the signatures above. `Other` sorts last after the alphabetical games.

- [ ] **Step 4: Run to verify pass** (same command; Expected: PASS).

- [ ] **Step 5: Commit** `git add src/lib/trackerGroups* src/lib/trackerName* && git commit -m "add tracker grouping and name helpers"`

### Task 2: ProgressRing

**Files:**
- Create: `src/lib/components/ProgressRing.svelte`, `src/lib/components/ProgressRing.test.ts`

**Interfaces:**
- Produces: `<ProgressRing percent={number | null} />` (≈28px SVG; mint arc via `stroke-dasharray`; at 100 shows a tick and a solid ring; otherwise the rounded percent as small text or no text if it does not fit, your call; `role="img"`).

- [ ] **Step 1: Write failing tests**
  - `percent 34` → `getByRole("img", { name: "34 percent done" })`.
  - `percent null` → name `"0 percent done"`.
  - `percent 140` → `"100 percent done"` and `-5` → `"0 percent done"` (clamped).
  - `percent 100` → element has `data-complete="true"`; 99 does not.
- [ ] **Step 2: Run** `bun run vitest run src/lib/components/ProgressRing.test.ts`; Expected: FAIL.
- [ ] **Step 3: Implement** the component per the interface.
- [ ] **Step 4: Run again**; Expected: PASS.
- [ ] **Step 5: Commit** `add ProgressRing`

### Task 3: TrackerMenu

**Files:**
- Create: `src/lib/components/TrackerMenu.svelte`, `src/lib/components/TrackerMenu.test.ts`

**Interfaces:**
- Produces: `<TrackerMenu trackerName={string} onDelete={() => void} />`. Button `aria-label="Actions for {trackerName}"`, `aria-haspopup="menu"`, `aria-expanded`; menu `role="menu"` with one `role="menuitem"` "Delete tracker…" (danger styling). Model the markup, styling and outside-click handling on the menu in `PackCard.svelte` (lines ~40–70 and `.menu` styles); do not refactor PackCard.

- [ ] **Step 1: Write failing tests**
  - Menu is closed initially; clicking the button shows `menuitem` "Delete tracker…".
  - Clicking the item calls `onDelete` once and closes the menu.
  - `Escape` closes the menu and focus is on the actions button.
  - Clicking outside (`document.body`) closes it.
- [ ] **Step 2: Run** `bun run vitest run src/lib/components/TrackerMenu.test.ts`; Expected: FAIL.
- [ ] **Step 3: Implement** the component.
- [ ] **Step 4: Run again**; Expected: PASS.
- [ ] **Step 5: Commit** `add TrackerMenu`

### Task 4: New tracker modal with optional name

**Files:**
- Modify: `src/lib/components/NewTrackerDialog.svelte`, `src/lib/components/NewTrackerDialog.test.ts`

**Interfaces:**
- Consumes: `resolveTrackerName` (Task 1), `DialogShell` (props `labelledBy`, `onClose`, `children`, `footer`).
- Produces: `NewTrackerDialog` props become `{ onCreated: (trackerId: string) => void; onClose: () => void }`.

- [ ] **Step 1: Write failing tests** (add to the existing file, keep the existing four passing):
  - `renders as a dialog`: `getByRole("dialog")` exists with heading "New tracker".
  - `Cancel closes`: click "Cancel" → `onClose` called; `Escape` also calls it.
  - `empty name uses the pack name`: choose pack `research`, leave name empty, create → `api.createTracker` called with `("research", "Research", [])`.
  - `spaces-only name uses the pack name`; and `"  My run "` is sent as `"My run"`.
  - `name field is not required` (`getByLabelText("Name")` has no `required`, placeholder "Defaults to the pack name").
- [ ] **Step 2: Run** `bun run vitest run src/lib/components/NewTrackerDialog.test.ts`; Expected: new tests FAIL.
- [ ] **Step 3: Implement.** Wrap the content in `DialogShell` (`labelledBy` → an `<h2 id>` "New tracker"). Drop the bordered card styles on the form. Footer: `Cancel` (`type="button"`, calls `onClose`) and `Create tracker` (`class="primary"`, `type="button"`, calls the same `submit` as the form's `onsubmit`, so Enter works too). In `submit`, pass `resolveTrackerName(name, selectedPack.name)`; remove `required` from the name input and add the placeholder.
- [ ] **Step 4: Run again**; Expected: all PASS.
- [ ] **Step 5: Commit** `move new tracker form into a modal, name optional`

### Task 5: Trackers page

**Files:**
- Modify: `src/routes/+page.svelte`
- Create: `src/routes/page.test.ts` (or follow where existing route tests live; `routes/` has none, so a colocated `src/routes/page.test.ts` is fine if vitest picks it up, otherwise put it in `src/lib/trackersPage.test.ts` importing `../routes/+page.svelte`)

**Interfaces:**
- Consumes: `groupTrackers`, `ProgressRing`, `TrackerMenu`, `NewTrackerDialog` (new props), `deleteTracker`, `listPacks`, `listTrackers`, `listPackEntries`.

- [ ] **Step 1: Write failing tests** (mock `$lib/api`, `$app/navigation`):
  - `shows a section per game with counts`: headings "Diablo II" and "Final Fantasy XIV" with counts, trackers under the right heading.
  - `missing-pack tracker is under "Pack missing"` and still has an actions menu.
  - `each row has a ring` with the right aria-label.
  - `delete asks for confirmation`: open menu → "Delete tracker…" → `window.confirm` mocked false → `deleteTracker` not called; true → called with the id and the list reloads.
  - `New tracker opens the modal`: click "New tracker" → dialog visible; `onClose` hides it.
  - `no trackers → no section headings`.
- [ ] **Step 2: Run** `bun run vitest run <that test file>`; Expected: FAIL.
- [ ] **Step 3: Implement.** Keep `packs` from `listPacks()` in state (it already feeds `hasPacks`). Replace the flat list with `groupTrackers` output: "Pack missing" section first (when non-empty), then one `<section>` per game with `<h2>` = game and a count. Row = `<a>` (or the missing-pack `<button>`) containing ring, name (ellipsis on overflow) and `trackerMeta`; `TrackerMenu` sits beside it, outside the link. Remove the old standalone delete button and the "Pack missing" badge only if the section header makes it redundant (keep the badge otherwise). Pass `onClose={() => (showNew = false)}` to the dialog.
- [ ] **Step 4: Run again**; Expected: PASS. Then `bun run check`; Expected: 0 errors.
- [ ] **Step 5: Commit** `group trackers per game with actions menu and progress ring`

### Task 6: Add pack hover fix

**Files:**
- Modify: `src/app.css`, `src/routes/packs/+page.svelte`, `src/lib/components/DialogShell.svelte`
- Create: `src/lib/hoverStyles.test.ts`

- [ ] **Step 1: Write failing test** `hoverStyles.test.ts`: read `src/app.css`, `src/routes/packs/+page.svelte` and `DialogShell.svelte` as text (`fs.readFileSync`); assert `app.css` defines `--hm-accent-hover: #75dac1` and that no `:hover` rule in these files uses `color-mix(`.
- [ ] **Step 2: Run** `bun run vitest run src/lib/hoverStyles.test.ts`; Expected: FAIL.
- [ ] **Step 3: Implement.** Add `--hm-accent-hover: #75dac1;` (the value of the old 85% mix) and replace each `color-mix(...)` hover with it; also give `.btn.primary:hover:not(:disabled)` an explicit `border-color: var(--hm-accent-hover)` so the generic hover border can't leak through. Danger hovers keep their mix unless the same check fails; if so add `--hm-danger-hover`.
- [ ] **Step 4: Run** the test (PASS), then `bun run test` (full suite PASS) and `bun run check` (0 errors).
- [ ] **Step 5: Verify in the app** on Dan's machine (`bun run tauri dev`): hover Add pack, New tracker's Create and the pack dialog buttons; none turn transparent. If Add pack still does, inspect its computed hover styles in devtools and fix the rule that wins (note the finding in the commit message).
- [ ] **Step 6: Commit** `fix primary button hover colour`
