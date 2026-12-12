# Pack Management — Design

Date: 2026-12-12
Status: draft, awaiting approval
Design reference: claude.ai artifact "Hermes pack management" (six screens:
Packs page, Add review, Update, Add error, Remove, Trackers with a missing pack)

## Intent

Hermes is about to go to alpha testers who will **write their own packs**. The
pack author (Kit today, testers soon) is the main user of this feature: the
person adding a pack is usually the person who just wrote it, not someone
installing a polished download.

Today packs are read once at startup from the packs folder; the authoring loop
is "edit the YAML in the folder, restart the app". Broken files are skipped with
a log line nobody sees, and the format silently ignores typos.

This feature gives authors a Packs page with a fast, honest edit loop, and
error messages good enough that a tester can fix their own pack without asking.

### Success looks like

- An author edits a pack in the folder, presses Reload, and sees either the
  change applied or exactly what is wrong, with line numbers.
- A tester can add a pack file from anywhere, see what it contains and what it
  will change before anything is installed.
- No action loses tracker progress without the user explicitly choosing that.

## Goals

- Packs page listing loaded packs and files that failed to load.
- Reload the packs folder while the app runs, with a change summary when it
  affects trackers.
- Add a pack from outside the folder (file picker or drag and drop), with
  review, update and error screens.
- Remove a pack, choosing whether its trackers are kept or deleted.
- Trackers page handles trackers whose pack is missing.
- Validation that reports **every** problem in a file, each with a line number
  and a field path, in plain language.
- Required `name` and `game` fields in the pack format.

## Non-goals

- Keeping old versions of a pack or switching back to one (the design's "Keep
  a copy of v1" checkbox is dropped).
- Watching the folder for changes; reloading is manual.
- "Last opened" on tracker rows (would need new tracking; rows show variants
  and % done instead).
- Sharing/downloading packs, a pack editor, or a published schema document.

## Anti-goals (failure even if it "works")

- Progress silently lost or changed by a reload or update.
- An error message that only says "parse error" or stops at the first problem.
- What the app shows disagreeing with what is in the folder (this is why a
  broken pack is treated as missing, not kept in memory; see Reload).
- An unreviewed file sneaking in between preview and apply.

## Constraints

- Tauri 2 + SvelteKit (Svelte 5 runes) + SQLite via sqlx; follow existing
  patterns (`commands.rs`, `db.rs`, `api.ts`, `types.ts`, components with
  vitest tests, Rust unit tests in-module).
- Engine stays pack-agnostic: the frontend never interprets pack structure
  (see `2026-12-10-pack-tracker-engine-design.md`).
- Packs folder is `AppState.packs_dir` (`$HERMES_PACKS_DIR` or
  `<app data>/packs`). It is the single source of truth for installed packs.
- Progress is stored by `(tracker, variant, stage, group, objective)` ids, so
  rows for steps removed from a pack survive untouched in the DB.

## Approaches considered

All approaches keep **Rust as owner** of pack loading, validation and diffing,
with the Svelte side only rendering results. Validating/diffing in TypeScript
was rejected: it duplicates the pack model and breaks the pack-agnostic
frontend rule. A folder watcher was rejected in favour of a manual Reload
button (the author decided).

The choice was about how precisely errors point into the file:

1. **Line numbers for every error (chosen).** Parse YAML with a library that
   keeps source positions for every node, so rule errors (missing stage,
   duplicate id) carry a line as well as a path. Cost: replacing `serde_yaml`
   (which is archived upstream anyway).
2. Line numbers for syntax/type errors only; rule errors get a path but no
   line. Cheaper, but weakest exactly where testers need help most.

Chosen because the error screen is the testers' most-used screen.

## Design

### 1. Pack format changes

- New required top-level fields: `name` (display name, e.g. "Zodiac Weapons")
  and `game` (e.g. "Final Fantasy XIV").
- Existing top-level `source:` (free text) becomes a known optional field.
- **Unknown fields are errors** on every structural type (pack, stage, group,
  objective, item, cost, item cost). Variant entries stay free-form beyond `id`,
  because packs store their own per-variant data there (e.g. `relic:`).
- `packs/ffxiv-zodiac.yaml` gets `name: Zodiac Weapons` and
  `game: Final Fantasy XIV`.
- `PackSummary` exposes the real `name` (and `game`, `version`) instead of
  repeating the id.

### 2. Validation

One function takes file text and returns either a validated `Pack` or a list
of problems. It collects all problems rather than stopping at the first, except
where a syntax error makes further checks meaningless.

Each problem has:
- `message`: plain-language headline, e.g. `Stage "nexus" requires "novus2",
  which doesn't exist`.
- `hint` (optional): one more sentence, e.g. `This version of Hermes only knows
  one_variant_per_stage. The pack may need a newer Hermes.`
- `line` and `column` (1-based), and `path` (e.g. `stages[5].requires`).

Checks, at least:
- Not YAML at all / syntax error (line, column).
- Missing required field (pack id, version, name, game, slot_rule, variants,
  stages; ids and names on children), wrong type, unknown field.
- Unknown enum value (`slot_rule`, objective `type`).
- Duplicate ids: stages, variants, items, objectives within a stage or group,
  groups within a stage.
- `requires` names a stage that doesn't exist; `requires` cycles.
- Counter/gauge objective without `target`.
- Cost references an `item` not in `items`; `duty` not in `duties`.
- Cost with neither or both of `item` and `currency`.

The same validator is used at startup, on Reload and on Add.

### 3. Pack registry (Rust state)

`AppState.packs: Vec<Pack>` becomes a registry behind a lock (e.g.
`RwLock<PackRegistry>`), holding for each pack file in the folder either:
- **Loaded**: file name, validated pack, file size; or
- **Failed**: file name and its problems.

Two files with the same pack id: the first (sorted by file name) loads, the
second is a Failed entry whose problem says which file already provides that id.

All existing commands read packs through the registry. A tracker whose pack id
has no Loaded entry is **missing**.

### 4. Pack changes summary (diff)

Comparing an installed pack with an incoming one, per step (objective,
identified by stage id + group id + objective id):
- **Added**: step id not in installed. Starts at 0 in every tracker.
- **Renamed or re-targeted**: same id, different name template or target.
  Progress kept; displayed value is capped at the new target.
- **Removed**: id not in incoming. Progress rows stay in the DB but are hidden;
  they reappear if the step comes back.

Also reported: stages and variants added/removed (counts in the summary,
names in "See every change"). Variants removed from a pack disappear from
trackers' columns (the view already skips unknown variant ids); their
`tracker_variants` and progress rows are kept.

Plus: number of trackers using the pack, and installed vs incoming version.

Edge cases (calls made while writing this up):
- An objective whose `type` changes under the same id and group keeps its
  progress key, so it counts as **re-targeted** (value capped at the new max).
- An objective that moves into or out of a group, or to another stage, changes
  its progress key, so it shows as **removed + added**.

**What needs confirmation.** A change is *progress-affecting* if it adds,
removes, renames or re-targets a step (as above), adds or removes a stage or
variant, or changes a stage's `requires` or `ordered` (which change what is
locked). Everything else (notes, `source`, costs, items, duties, variant
attributes, order, `name`, `game`, `version`) is *cosmetic*. Only
progress-affecting changes to a pack used by trackers trigger the Apply/Cancel
summary; cosmetic edits apply straight away, so the "edit a note, Reload" loop
never shows an empty dialog. (Call: keeps the author's main loop fast.)

**A missing pack id coming back** (via Reload or Add) can't be compared with
anything, because old versions aren't kept. It is treated as a new pack: Add
shows the review screen with an extra line "N trackers will use this pack
again", and Reload lists it under "Packs back" in the confirmation, with no
step diff. Saved progress on steps the pack no longer has stays hidden.

`build_tracker_view` must cap a stored value at the step's current max
(currently it does not; see `view.rs` objective value).

### 5. Two-step operations: preview, then apply

Reload and Add each work in two steps so that exactly what was reviewed is
what gets installed:
- **Preview** reads and validates, computes the summary, stores the result in
  `AppState` as a pending operation, and returns it with a token.
- **Apply(token)** installs the stored result (it does not re-read files). A
  stale or unknown token is rejected and the UI re-runs preview.
- The preview records a fingerprint of what it read: the folder's file list
  with content hashes (plus the source file's hash for Add). Apply first
  re-checks the fingerprint; if anything changed, the token is **stale**, nothing
  is applied, and the UI re-runs preview and shows the fresh result with a
  line "The files changed since you looked; here's the latest." (Call: required
  by the "matches the folder" anti-goal.)
- **Cancel** discards the pending operation.

Only one pending operation at a time; a new preview replaces the previous one.

### 6. Reload (editing in the folder)

Triggered by the page-level Reload button or the Reload button on a failed
card (both reload the whole folder).

- Rescan the folder and validate every file.
- If no pack used by a tracker changes (packs with no trackers, new packs,
  failures, or no changes at all): apply immediately, show a short "Reloaded"
  confirmation listing what changed (if anything).
- If any pack used by trackers changes in content, disappears, or becomes
  broken: show the reload summary (one section per affected pack, same format
  as the update screen) with **Apply** / **Cancel**. The reload is **all or
  nothing** (decided by the author): the summary also lists the changes that
  wouldn't need confirmation on their own (new packs, fixed or new failures,
  untracked packs, cosmetic edits), Apply installs all of it, and Cancel keeps
  everything as loaded before, the safe changes included.
- A pack that is now broken counts as **missing** after Apply: its trackers
  show "pack missing" and the Packs page shows the Failed card. It is not kept
  in memory from before (decided: avoids confusion).
- At startup, everything is applied without asking (as today).

### 7. Add pack (a file from outside the folder)

Entry points: "Add pack" button, the drop zone ("choose a file" link), and
dropping a `.yaml`/`.yml` file anywhere on the Packs page. Needs a file dialog
(Tauri dialog plugin) and window drag-drop events; capabilities updated.

After validating the chosen file:
- **Errors** → error screen (screen 4): file name, every problem with message,
  hint, `line N · path`. Buttons: Copy details (file name + all problems as
  plain text), Close, Choose another file. Nothing is installed.
- **New pack id** → review screen (screen 2): name, version, file name, size,
  source folder; game, pack id, stages, variants; the passed checks list;
  Change file / Cancel / Install pack.
- **Pack id already installed** → update screen (screen 3), whatever the
  version: installed vs incoming version, stage/variant counts, the summary
  (added / renamed or re-targeted / removed, each with its consequence line),
  "See every change" expander, Cancel / Update. If the incoming version is the
  same or lower, the screen says so but does not block. No keep-a-copy checkbox.

Install copies the file into the packs folder. File name: the pack id +
`.yaml`. On update, the old file for that id is replaced (if it had a different
name, the old one is removed so the id isn't duplicated). The original file is
never touched.

Folder collisions (calls, chosen so an install never destroys an author's
work in progress):
- Only a **Loaded** file with the same id is ever replaced. Failed files are
  never overwritten or removed by Add.
- If `<id>.yaml` is taken by some other file (Failed, or a different id), the
  install uses the first free name `<id>-2.yaml`, `<id>-3.yaml`, ….
- Failed files never claim an id in the duplicate rule (§3), so a broken draft
  can't shadow an installed pack. When a Failed file can be read far enough to
  show a pack id that matches the incoming one, the review or update screen
  warns: "zodiac-wip.yaml in your packs folder also looks like this pack and
  couldn't load".
- If the chosen file is already inside the packs folder, Add runs Reload
  instead.

### 8. Remove pack

From the card's ⋯ menu → Remove pack… (screen 5).
- If no trackers use it: simple confirmation.
- If trackers use it: list them (name, variant count, % done) and a choice:
  - **Keep the trackers and their progress** (default): they show "pack
    missing" until a pack with the same id is added again.
  - **Delete the N trackers too**: button text becomes "Remove pack and N
    trackers"; deletes the trackers, their `tracker_variants` and progress rows.
- The file goes to the system trash. If trashing isn't available, ask before
  deleting it permanently.

"Remove file" on a Failed card trashes that file (simple confirmation).

### 9. Packs page (screen 1)

- New route `/packs`. Header gains Trackers / Packs navigation (current page
  marked), from the design.
- Title area: "Library · N files", heading, one-line description.
- Actions: Open packs folder, **Reload** (addition to the design), Add pack.
- Loaded card: initial letter, name, version, "Loaded", game, variant and
  stage counts, `id · file name`, "Used by N trackers" (links to Trackers),
  ⋯ menu: Show file in folder, Update from file… (goes through Add, expects
  the same id; a different id is shown as a new pack), Remove pack….
- Failed card: file name, "Couldn't load", first problem with line/column and
  a pointer to fix-and-Reload, buttons Reload / Show in folder / Remove file.
  Clicking through shows all problems (same list as the error screen).
- Drop zone, and the packs-folder path footer.
- Empty state: "No packs yet. Add one to start a tracker."

### 10. Trackers page with missing packs (screen 6)

- Trackers list rows show variant count and % done (new data from
  `list_trackers`, or a new command).
- One banner per missing pack id: "N trackers need the pack <id>", progress-is-
  saved line, and an action:
  - **Add pack** if no Failed file in the folder could be that pack;
  - **See Packs** with "<id> couldn't load" if a Failed file declares that id
    (or the id can't be determined because the file isn't valid YAML; then the
    banner just points to the Packs page when any Failed file exists).
- Rows for those trackers: "Pack missing" badge and Delete tracker (confirm).
  Clicking the row goes to the banner's action instead of opening the grid.
- "New tracker" is disabled when no packs are loaded.
- Opening `/tracker/<id>` directly for a missing pack shows a short "pack
  missing" message with the same action, not an error.

### 11. Commands (sketch, names up to the builder)

`list_pack_entries`, `preview_reload`, `preview_add(path)`,
`apply_pending(token)`, `cancel_pending`, `remove_pack(id, delete_trackers)`,
`remove_failed_file(file_name)`, `delete_tracker(id)`, `reveal_pack_file`,
`open_packs_dir`; `list_trackers` extended (variant count, % done, pack
missing).

## Decided by the author

- Workflow C: Reload for files edited in the folder, Add review for files from
  elsewhere. Reload shows the summary too.
- No previous-version copies.
- `name` and `game` are mandatory.
- Any same-id file is an update regardless of version.
- A broken pack is treated as missing until fixed.
- Reload is all or nothing: one Apply/Cancel for the whole folder.
- Line numbers for every error.
- No "last opened". Unknown fields are errors (variants exempt). Copy details
  copies plain text. Page-level Reload button.

## Left to the builder

- Which YAML library with source positions to use (e.g. `saphyr`,
  `marked-yaml`, or similar), and whether to deserialize from its tree into the
  existing structs or walk it by hand. Requirement: every validation problem
  gets a line; the zodiac pack and existing tests must keep passing.
- Exact command names and payload shapes; where pending state lives.
- How % done is computed for tracker rows (reuse view progress totals).
- Trash implementation (e.g. the `trash` crate).
- Visual details follow the design artifact and the existing `--hm-*` tokens.
