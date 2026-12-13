# Kanban packs (stages without variants) — Design

Date: 2026-12-13
Status: approved for implementation planning
Size: project

## Intent

Hermes packs today all have a variant axis (zodiac jobs, leveling jobs): the
tracker is a stage × variant grid. Some games have no such axis, only a long
list of stages that unlock each other. The first one is Coral Island research
(`packs/coral-island-research.yaml`): each research is a stage with counter
objectives (bars, wood, coins), and some research needs earlier research done
first.

For such a pack a one-column grid is useless. Dan wants a board that shows at a
glance what can be worked on now: four columns, **Locked**, **Not started**,
**In progress**, **Done**, one card per stage. Cards move between columns on
their own, from progress. Each card can carry a free-text note, for example
which chest the materials are stored in.

## Goals

- A new pack kind, `type: kanban`: no `variants`, only `stages`.
- `requires` accepts a list of stages; a stage is locked until **all** of them
  are done. Applies to both pack kinds.
- The pack field `slot_rule` is renamed `type` (values `variants`, `kanban`),
  because it now picks the pack's kind and view, not a slot rule.
- Tracker page shows a four-column board for kanban packs. Card column:
  - **Locked** if any required stage isn't done (wins over everything else);
  - else **Done** if every objective is complete;
  - else **In progress** if any objective has a value above zero (1 coin, one
    checked step);
  - else **Not started**.
- Clicking a card opens the existing step panel for that stage.
- Each card has one free-text note per tracker, editable from the panel and
  shown on the card.

## Non-goals

- Moving cards by hand (drag and drop between columns). Placement is derived
  from progress only.
- Shared inventory across stages (wood entered on one card doesn't count on
  others).
- Notes on grid (variants) trackers. The storage allows it later.
- Any change to how variants packs look or behave, apart from `requires`
  lists and the `type` rename.

## Anti-goals

- A card must never sit in a column that contradicts its progress (a stage with
  steps entered showing as Not started, a finished one outside Done unless it is
  locked).
- No saved progress or note is ever deleted by a pack update; data for stages
  that disappear stays in the database, like progress does today.
- Existing variants packs must keep working once their `slot_rule:` line is
  renamed to `type:`.

## Constraints

- Tauri 2 + SvelteKit/Svelte 5, SQLite via sqlx; packs are YAML loaded from the
  packs folder and validated in `validate.rs` with located problems.
- Frontend stays pack-agnostic: it gets resolved shapes from Rust and never
  reads pack fields itself.
- Dark mode design tokens (`--hm-*` in `src/app.css`) and existing chip/card
  states (progress, done, empty, locked) are the visual vocabulary.

## Approaches

- **A. Same engine, board view (picked by Dan).** Kanban packs run through the
  existing engine with one hidden internal variant. Validation, reload/update
  diffs, mark-all-done, `set_objective`, `complete_stage` and the step panel
  keep working unchanged. The view gains what the board needs; the tracker page
  renders a board instead of the grid when the pack is kanban. Trade-off: an
  internal variant id that the user never sees.
- **B. Separate kanban model end to end.** Own pack struct, view and commands
  with no variants. Cleaner types, but duplicates validation, diffing and reload
  handling (`validate.rs`, `diff.rs`, `ops.rs`) and every future engine change.
  Rejected.

## Design

### Pack format

```yaml
pack: coral-island-research
version: 1
name: Research
game: Coral Island
type: kanban
stages:
  - id: pickaxe2
    name: Silver Pickaxe
    requires: [pickaxe1]      # list; a single id `requires: pickaxe1` stays valid
    objectives: [...]
```

- `slot_rule` → `type`. Hard rename, no alias, as was done for
  `one_variant_per_stage` → `variants`. An old `slot_rule:` line gets a
  problem whose hint says to rename it to `type:`. Unknown `type` values keep
  the existing "this version of Hermes only knows …" problem, listing both.
- Update `packs/ffxiv-zodiac.yaml`, the leveling and crafting/gathering packs,
  and their generators (`gen.py`, `gen_dohdol.py`) to emit `type: variants`.
- `type: kanban`: `variants` must be absent (problem if present, located on
  the `variants` key). `type: variants`: `variants` required and non-empty, as
  today.
- `requires`: a string or a list of strings. Every id must exist and come
  earlier in the file (existing rule, now per entry, problem path
  `stages[i].requires[j]` for lists). Duplicate ids in one list are a problem.
  An empty list means no requirement.

### Engine

- `Stage.requires` becomes `Vec<String>` (deserialized from string or list).
  Locking: a cell is locked unless every required stage is in the variant's
  completed set. "Completed" keeps today's meaning (unlocked and every
  objective complete), so locks cascade: if a pack update locks a finished
  stage, stages that need it lock too. Skipped-stage behaviour is unchanged.
  A stage with no objectives (0/0) counts as done once unlocked, as today.
- Kanban packs get one internal variant (id fixed in code, e.g. `_`) added at
  parse time, with no attrs and no skipped stages. Template text in a kanban
  pack is left as written, as `resolve_template` does today for unknown paths;
  no new template validation.
- Creating a kanban tracker stores that single variant; the New tracker dialog
  hides the variant picker for kanban packs.
- `VariantStageProgress` gains `started: bool` (any objective value > 0).
  The board column is computed in one place (Rust or a small TS helper,
  builder's choice) using the rules in Goals.
- `TrackerView` gains the pack's `type` so the page picks grid or board, and
  `notes` (stage id → text) for the board.
- Pack diff: `lockingChanged` compares `requires` as lists (order-insensitive).
- A pack update that changes `type` (variants ↔ kanban) is refused with a
  problem ("a pack can't change type; give it a new pack id"), because existing
  trackers' progress is stored under variant ids that wouldn't match.

### Notes

- New migration: `stage_notes(tracker_id, stage_id, text, PRIMARY KEY
  (tracker_id, stage_id))`. Empty text deletes the row. Deleted with the
  tracker.
- Command `set_stage_note(trackerId, stageId, text)` returns the updated
  `TrackerView` like the other commands.
- Panel: a note field under the stage title, saved on blur (and debounced while
  typing). Card: the note's first line, truncated, with a note icon.

### Board

```
 LOCKED (12)      NOT STARTED (3)   IN PROGRESS (2)     DONE (5)
 ┌────────────┐  ┌──────────────┐  ┌───────────────┐  ┌────────────┐
 │🔒 Gold Pick │  │ Copper Axe   │  │ Silver Pickaxe│  │ Bronze Pick│
 │ needs:      │  │ ░░░░░░  0/3  │  │ ██░░░░  1/3   │  │ ██████ 3/3 │
 │ Silver Pick │  └──────────────┘  │ 📝 chest 2    │  └────────────┘
 └────────────┘                     └───────────────┘
```

- Columns in the order above, each with a count; cards inside a column keep
  pack order. Columns scroll independently.
- Card: stage name, progress bar with done/total steps, note line if any.
  Locked cards show which required stages are still missing.
- Clicking any card, locked ones included, opens the step panel below the
  board (same layout as the grid). Steps of a locked stage are read-only, as
  locked chips are disabled today; its note stays editable.
- Header overall done/total keeps working from the view.

## Calls made in this design (Dan can override)

- Field name `type`, values `variants` and `kanban`.
- Single-string `requires` stays valid, so existing packs only need the
  `type` rename.
- Notes are kanban-only in the UI for now.
- Locked cards can be opened to read steps and edit the note.
- Locked wins over progress (possible after a pack update adds a requirement),
  and locks cascade as they do in the grid today.
- A pack update can't switch `type`; it's refused at add/reload.
- No template checking for kanban packs; text shows as written.

## Left to the builder

- Internal variant id and where it is injected.
- Whether the column rule lives in Rust or TS.
- Board component structure, card styling within the existing tokens, column
  scrolling, keyboard access.
- How the tracker list and Packs page describe kanban packs (stage count
  instead of variant count).
