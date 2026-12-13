# Kanban Packs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `type: kanban` packs (stages only, no variants) shown as a four-column board with per-card notes, make `requires` take a list, and rename `slot_rule` to `type`.

**Architecture:** Kanban packs go through the existing engine with one internal variant (`_`) injected after parsing, so validation, diffs, reload, `set_objective` and `complete_stage` are reused. `TrackerView` gains the pack type, per-cell `started`/`missing`, and the tracker's notes; the tracker page renders `KanbanBoard` instead of `TrackerGrid` for kanban packs. Notes live in a new `stage_notes` table.

**Tech Stack:** Tauri 2, Rust (serde, marked_yaml, sqlx/SQLite), SvelteKit + Svelte 5, vitest, bun.

**Spec:** `docs/superpowers/specs/2026-12-13-kanban-packs-design.md`

## Global Constraints

- Pack field is `type`, values exactly `variants` and `kanban`. `slot_rule` is a hard rename: no alias.
- Old `slot_rule:` line → problem "Unknown field \"slot_rule\"" with hint `Rename slot_rule: to type:.`
- Unknown `type` value → problem `Unknown pack type "<value>"`, hint `This version of Hermes only knows variants, kanban. The pack may need a newer Hermes.`
- `requires` accepts a string or a list; locked until **all** listed stages are completed (unlocked and every objective complete, so locks cascade).
- Board columns, in order: Locked, Not started, In progress, Done. Rule: locked → Locked; else all objectives complete → Done; else any objective value > 0 → In progress; else Not started.
- Notes: one per (tracker, stage); empty text deletes the row; never deleted by pack updates; deleted with the tracker.
- A pack update that changes `type` is refused with problem `A pack can't change type (was <old>, now <new>)`, hint `Give it a new pack id instead.`
- Frontend stays pack-agnostic; style with existing `--hm-*` tokens.
- Run Rust tests with `cargo test` in `src-tauri/`; frontend with `bun run test` and `bun run check`.

## Review Focus

- A pack file still using `slot_rule:` should fail with the rename hint, not a generic unknown-field list (Task 1 test `old_slot_rule_says_rename_to_type`).
- A stage's `type:` typo and the pack's `type:` typo must get different messages; today both paths hit the "Unknown step type" branch (Task 1 test `unknown_pack_type_is_not_a_step_type`).
- A card with a counter at 3/5 and nothing else is In progress; a card with progress whose requirement is no longer met is Locked, not In progress (Task 5 tests).
- Typing a note and immediately closing the panel must still save it (Task 6 test `note_saves_on_close`).
- A tracked pack that switches type on reload is refused and its trackers keep showing old progress (Task 4 test `type_change_on_reload_is_refused`).

---

### Task 1: Pack format: `type`, optional `variants`, `requires` lists

**Files:**
- Modify: `src-tauri/src/pack.rs`, `src-tauri/src/validate.rs`
- Modify (rename `slot_rule:` → `type:`): `packs/ffxiv-zodiac.yaml`, `packs/coral-island-research.yaml`, plus the leveling and crafting packs in the installed packs folder (`~/.local/share/com.kit.hermes/packs`)
- Modify test helpers that build `Pack`/`Stage` literals: `view.rs`, `diff.rs`, `commands.rs`, `ops.rs` tests (`slot_rule` field → `pack_type`, `requires: None` → `requires: vec![]`, `Some("x".into())` → `vec!["x".into()]`)

**Interfaces:**
- Produces:
  - `pub enum PackType { Variants, Kanban }` (serde snake_case, also `Serialize`), field `Pack.pack_type: PackType` with `#[serde(rename = "type")]`.
  - `Pack.variants: Vec<Variant>` with `#[serde(default)]`.
  - `Stage.requires: Vec<String>`, deserialized from a string or a list (`#[serde(default)]`).
  - `pub const KANBAN_VARIANT: &str = "_";` in `pack.rs`. `parse_pack` returns kanban packs with `variants == [Variant { id: "_", skip_stages: [], attrs: {} }]`.

- [ ] **Step 1: Write failing tests in `validate.rs`**

Update `minimal()` to `type: variants`. Add a `minimal_kanban()` (`type: kanban`, stages `s1`, `s2` with `requires: [s1]`, no `variants`). Tests:
  - `parses_kanban_pack_with_internal_variant`: `pack_type == PackType::Kanban`, `variants.len() == 1`, `variants[0].id == KANBAN_VARIANT`, `stages[1].requires == vec!["s1"]`.
  - `single_string_requires_still_parses`: zodiac `zenith.requires == vec!["relic"]`.
  - `kanban_pack_rejects_variants`: kanban text plus `variants:\n- id: A` → one problem at path `variants`, message `A kanban pack has no variants`.
  - `variants_pack_still_needs_variants`: existing `no_variants_or_stages` still passes.
  - `old_slot_rule_says_rename_to_type`: `minimal()` with `type: variants` replaced by `slot_rule: variants` → hint `Rename slot_rule: to type:.`, path `slot_rule`.
  - `unknown_pack_type_is_not_a_step_type`: `type: nope` → message `Unknown pack type "nope"`, hint as in Global Constraints, line 5, path `type`.
  - Replace `unknown_slot_rule_explains_itself` and `old_slot_rule_name_is_rejected` with the two tests above.
  - `requires_list_entry_unknown`: `requires: [s1, s9]` → message `Stage "s2" requires "s9", which doesn't exist`, path `stages[1].requires[1]`.
  - `requires_list_entry_later`: requiring a later stage → existing "which comes after it" message, path `stages[i].requires[j]`.
  - `requires_list_duplicate`: `requires: [s1, s1]` → message `Stage "s2" requires "s1" twice`.
  - Existing `requires_unknown_stage` (single string) now reports path `stages[0].requires[0]`; `locate` falls back to the scalar, so the line is unchanged.

- [ ] **Step 2: Run** `cargo test validate` in `src-tauri/`. Expected: compile errors / FAIL.

- [ ] **Step 3: Implement**
  - `pack.rs`: `PackType`, `pack_type`, optional `variants`, `requires: Vec<String>` via an untagged `OneOrMany` helper (or a custom `deserialize_with`); `KANBAN_VARIANT`.
  - `validate.rs`: `check_rules` reports `A kanban pack has no variants` when kanban and `variants` is non-empty, and the existing "needs at least one variant" only for `Variants`. `check_stage` loops `requires` with path `{at}.requires[{j}]` and reports duplicates. `shape_problem`: `UnknownFieldError` with name `slot_rule` gets hint `Rename slot_rule: to type:.`; unknown-variant branch checks `path == "type"` (pack type, `PACK_TYPES = ["variants", "kanban"]`) before `path.ends_with(".type")` (step type). Remove `SLOT_RULES`.
  - `parse_pack`: after `check_rules` passes, for kanban set `pack.variants = vec![internal variant]`.

- [ ] **Step 4: Update pack files and test helpers** (see Files). Run `cargo test`. Expected: all PASS.

- [ ] **Step 5: Commit** `pack format: type field, kanban packs, requires lists`.

### Task 2: Engine: multi-requires locking, `started`, `missing`, pack type and notes in the view

**Files:**
- Modify: `src-tauri/src/view.rs`, `src-tauri/src/commands.rs` (call sites), `src-tauri/src/diff.rs`

**Interfaces:**
- Consumes: Task 1 `Stage.requires: Vec<String>`, `PackType`.
- Produces:
  - `pub type Notes = HashMap<String, String>;` (stage id → text) in `view.rs`.
  - `build_tracker_view(tracker_id: &str, pack: &Pack, variant_ids: &[String], progress: &ProgressMap, notes: &Notes) -> TrackerView`.
  - `VariantStageProgress` gains `started: bool` and `missing: Vec<String>` (labels of required stages this variant hasn't completed, in `requires` order; empty when unlocked).
  - `TrackerView` gains `pack_type: PackType` (JSON `packType`: `"variants" | "kanban"`) and `notes: Notes`, filtered to stage ids present in the pack.

- [ ] **Step 1: Write failing tests in `view.rs`**
  - `stage_with_two_requirements_waits_for_both`: stage_c `requires: [stage_a, stage_b]`; finish a only → c locked, `missing == ["Stage B"]` (use the helper's labels); finish b → unlocked, `missing` empty.
  - `locks_cascade_through_finished_stages`: b finished but locked (a unfinished) → c (requires b) locked too.
  - `started_is_true_for_any_value_above_zero`: counter at 1 of 5 → `started`; nothing entered → not started; check at 1 → started.
  - `view_carries_pack_type_and_known_notes`: notes `{stage_a: "chest 2", gone: "x"}` → `view.notes == {stage_a: "chest 2"}`, `pack_type == Variants`.
- In `diff.rs`: `requires_order_change_is_not_a_locking_change` (`[a, b]` → `[b, a]` gives empty `locking_changed`); keep `requires_or_ordered_change_is_locking_change` passing with lists.

- [ ] **Step 2: Run** `cargo test view diff`. Expected: FAIL.

- [ ] **Step 3: Implement.** Locked = any `requires` id not in the variant's completed set; `missing` maps those ids to stage names. `started` = any objective `value > 0`. Diff compares `requires` as sorted lists. Callers that have no notes (`summarize`, `plan_completion`) pass `&Notes::new()`.

- [ ] **Step 4: Run** `cargo test`. Expected: PASS.

- [ ] **Step 5: Commit** `engine: requires lists, started/missing, pack type and notes in view`.

### Task 3: Notes storage, commands, kanban trackers

**Files:**
- Create: `src-tauri/migrations/0003_stage_notes.sql`
- Modify: `src-tauri/src/db.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (register command), `src-tauri/src/pack_commands.rs` (`library_view`)

**Interfaces:**
- Consumes: Task 2 `build_tracker_view(..., notes)`, `Notes`; Task 1 `KANBAN_VARIANT`, `PackType`.
- Produces:
  - Table `stage_notes(tracker_id TEXT NOT NULL REFERENCES trackers(id), stage_id TEXT NOT NULL, text TEXT NOT NULL, PRIMARY KEY (tracker_id, stage_id))`.
  - `db::get_stage_notes(pool, tracker_id: &str) -> Result<Notes, sqlx::Error>`.
  - `db::set_stage_note(pool, tracker_id: &str, stage_id: &str, text: &str) -> Result<(), sqlx::Error>`: upsert; whitespace-only text deletes the row.
  - Tauri command `set_stage_note(tracker_id: String, stage_id: String, text: String) -> Result<TrackerView, String>`; errors `stage <id> not in pack` for unknown stage.
  - `PackSummary` gains `pack_type: PackType` (JSON `packType`).
  - `get_pack_variants` returns `[]` for kanban packs; `create_tracker` for a kanban pack ignores `variant_ids` and stores `[KANBAN_VARIANT]`.
  - Packs page entry `variantCount` is `0` for kanban packs.

- [ ] **Step 1: Write failing tests**
  - `db.rs`: `stage_notes_round_trip` (set, read back, overwrite); `blank_note_deletes_row` (`"  "` → `rows_in("stage_notes") == 0`); extend `delete_tracker_removes_all_its_rows` to seed a note and expect 0 rows after.
  - `commands.rs`: `kanban_tracker_uses_internal_variant` (create against a kanban pack with `variant_ids = []` → `get_tracker_variant_ids == ["_"]`); `set_stage_note_rejects_unknown_stage`.

- [ ] **Step 2: Run** `cargo test db commands`. Expected: FAIL.

- [ ] **Step 3: Implement.** Add `stage_notes` to the table list in `delete_tracker_rows`. Every command that returns a `TrackerView` (`get_tracker_view`, `set_objective`, `complete_stage`, `reorder_variants`, `set_stage_note`) loads notes with `get_stage_notes`.

- [ ] **Step 4: Run** `cargo test`. Expected: PASS.

- [ ] **Step 5: Commit** `stage notes and kanban trackers`.

### Task 4: Refuse pack updates that change type

**Files:**
- Modify: `src-tauri/src/registry.rs`, `src-tauri/src/pack_commands.rs` (`reload_packs`), `src-tauri/src/ops.rs` (`preview_add`)

**Interfaces:**
- Produces:
  - `PackRegistry::reject_type_changes(&mut self, current: &PackRegistry)`: every loaded pack whose id is loaded in `current` with a different `pack_type` becomes a `FailedFile` with one problem (message/hint from Global Constraints, path `type`, located with `locate_in_text`), `declared_id` set.
  - `reload_packs` calls it on `next` before `compare_registries`, so the change shows as `Broken` (confirm needed when tracked) and the old pack stays loaded until confirmed. Note: after confirming, the pack is unloaded and its trackers show "pack missing", which keeps their data.
  - `preview_add` returns `AddPreview::Invalid` with that problem when the incoming pack's type differs from the installed one.

- [ ] **Step 1: Write failing tests** in `ops.rs`: `type_change_on_reload_is_refused` (zodiac → same id with `type: kanban` and no variants; `compare_registries` after `reject_type_changes` gives kind `Broken`, problem message `A pack can't change type (was variants, now kanban)`); `type_change_on_add_is_invalid`.

- [ ] **Step 2: Run** `cargo test ops`. Expected: FAIL.

- [ ] **Step 3: Implement** as in Interfaces.

- [ ] **Step 4: Run** `cargo test`. Expected: PASS.

- [ ] **Step 5: Commit** `refuse pack updates that change type`.

### Task 5: Frontend types, API, store and board column rule

**Files:**
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/trackerStore.svelte.ts`, `src/lib/trackerStore.test.ts` (add new fields to fixtures)
- Create: `src/lib/boardColumns.ts`, `src/lib/boardColumns.test.ts`

**Interfaces:**
- Consumes: Tasks 2–3 JSON shapes.
- Produces:
  - `types.ts`: `export type PackType = "variants" | "kanban";` `TrackerView.packType: PackType`, `TrackerView.notes: Record<string, string>`, `VariantStageProgress.started: boolean`, `VariantStageProgress.missing: string[]`, `PackSummary.packType: PackType`.
  - `api.ts`: `setStageNote(trackerId: string, stageId: string, text: string): Promise<TrackerView>`.
  - store: `setNote(stageId: string, text: string): Promise<void>` (sets `view` from the result, `error` on failure, no optimistic update).
  - `boardColumns.ts`: `export type BoardColumn = "locked" | "todo" | "doing" | "done";` `export const BOARD_COLUMNS: { id: BoardColumn; label: string }[]` = Locked, Not started, In progress, Done in that order; `columnOf(cell: VariantStageProgress): BoardColumn`; `groupStages(view: TrackerView): Record<BoardColumn, StageView[]>` (uses `perVariant[0]`, keeps pack order).

- [ ] **Step 1: Write failing tests** `boardColumns.test.ts`:
  - `locked wins over progress`: `{locked: true, started: true, progress: {done: 1, total: 1}}` → `"locked"`.
  - `all complete is done`: `{done: 3, total: 3}` → `"done"`.
  - `any value above zero is in progress`: `started: true, done: 0` → `"doing"`.
  - `nothing entered is not started` → `"todo"`.
  - `empty stage is done once unlocked`: `{done: 0, total: 0}` → `"done"`.
  - `groupStages keeps pack order inside a column`.
  - store: `setNote replaces the view with the server's`.

- [ ] **Step 2: Run** `bun run test -- boardColumns trackerStore`. Expected: FAIL.

- [ ] **Step 3: Implement** as in Interfaces.

- [ ] **Step 4: Run** `bun run test` and `bun run check`. Expected: PASS, 0 errors.

- [ ] **Step 5: Commit** `frontend types, note API and board column rule`.

### Task 6: Step panel: note field and read-only mode

**Files:**
- Modify: `src/lib/components/StageDetailPanel.svelte`, `src/lib/components/StageDetailPanel.test.ts`

**Interfaces:**
- Produces new optional props: `readOnly?: boolean` (steps, counters and "mark all done" disabled; default false), `note?: string | null`, `onNoteChange?: (text: string) => void`. The note field renders only when `onNoteChange` is given (so the grid is unchanged). `variantLabel` may be `""`; then no variant chip is shown.

- [ ] **Step 1: Write failing tests**
  - `shows the note and reports edits on blur`: type in the note textbox, blur → `onNoteChange` called once with the text.
  - `note_saves_on_close`: type, click Close without blurring → `onNoteChange` called before `onClose`.
  - `debounces while typing`: with fake timers, typing then 500 ms idle calls `onNoteChange` once.
  - `read-only disables steps but not the note`.
  - `no note field without onNoteChange`.

- [ ] **Step 2: Run** `bun run test -- StageDetailPanel`. Expected: FAIL.

- [ ] **Step 3: Implement.** Textarea labelled "Note" under the title; debounce 500 ms; flush on blur and before `onClose`; skip the call when text is unchanged.

- [ ] **Step 4: Run** `bun run test` and `bun run check`. Expected: PASS.

- [ ] **Step 5: Commit** `stage panel: note and read-only mode`.

### Task 7: Kanban board and tracker page wiring

**Files:**
- Create: `src/lib/components/KanbanBoard.svelte`, `src/lib/components/KanbanBoard.test.ts`
- Modify: `src/routes/tracker/[id]/+page.svelte`, `src/lib/components/NewTrackerDialog.svelte`, `src/lib/components/NewTrackerDialog.test.ts`

**Interfaces:**
- Consumes: Task 5 `groupStages`, `BOARD_COLUMNS`, types; Task 6 panel props; store `setNote`.
- Produces: `KanbanBoard` props `{ view: TrackerView; selectedStageId: string | null; onCardClick: (stageId: string) => void }`.

- [ ] **Step 1: Write failing tests** `KanbanBoard.test.ts`:
  - `renders four columns with counts` (headings "Locked (n)", "Not started (n)", "In progress (n)", "Done (n)").
  - `card shows name, done/total and first line of the note`.
  - `locked card lists what it still needs` (text `Needs: Silver Pickaxe`).
  - `clicking any card, locked included, calls onCardClick`.
  - `NewTrackerDialog`: `kanban pack shows no variant picker and can be created` (create is enabled with no variants selected; `createTracker` called with `[]`).

- [ ] **Step 2: Run** `bun run test -- KanbanBoard NewTrackerDialog`. Expected: FAIL.

- [ ] **Step 3: Implement**
  - Board: CSS grid of four columns, each scrolling independently, cards as buttons with the existing chip progress-bar look and state colors (locked/progress/done/empty); selected card outlined with `--hm-accent`; note line with a note icon, truncated with ellipsis.
  - Page: `{#if store.view.packType === "kanban"}` render `KanbanBoard`; on card click set `selected = { stageId, variantId: perVariant[0].variantId }`. Panel gets `variantLabel=""`, `readOnly={activeCell.locked}`, `note={store.view.notes[stageId] ?? ""}`, `onNoteChange={(t) => store.setNote(stageId, t)}`.
  - NewTrackerDialog: hide the variant list and drop the "pick at least one variant" requirement when the selected pack's `packType` is `kanban`.

- [ ] **Step 4: Run** `bun run test` and `bun run check`. Expected: PASS. Then `bun run tauri dev`, load `packs/coral-island-research.yaml`, create a tracker: Bronze Pickaxe in Not started, Silver Pickaxe in Locked with "Needs: Bronze Pickaxe"; enter 1 coin → Bronze moves to In progress; complete all → Done and Silver moves to Not started; add a note, close, reopen → note kept.

- [ ] **Step 5: Commit** `kanban board for stages-only packs`.

## Outside the repo

The leveling and crafting generators (`gen.py`, `gen_dohdol.py`, kept in the Hermes project files) and their generated YAML copies there already use `type: variants` (switched 2026-12-13). The copies installed in the packs folder still say `slot_rule:` and are renamed in Task 1.
