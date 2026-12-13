# Pack Cleanup and "Mark all done" Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove `duties`/`duty` and `items` from the pack format and the zodiac pack, rename `slot_rule: one_variant_per_stage` to `variants`, and add a "Mark all done" button to the stage detail panel.

**Architecture:** The first three tasks only remove or rename things in the Rust pack model (`pack.rs`), the validator, the view builder and fixtures. "Mark all done" adds a pure Rust function that plans the writes (and rejects skipped or locked cells), a transactional DB helper, a `complete_stage` Tauri command that returns the rebuilt `TrackerView`, and a frontend button wired through `api.ts` → `trackerStore` → the tracker page.

**Tech Stack:** Rust (Tauri 2, serde, sqlx/SQLite, tokio tests), Svelte 5 + TypeScript, vitest + @testing-library/svelte.

**Spec:** `docs/superpowers/specs/2026-12-13-pack-cleanup-and-mark-all-done-design.md`

## Global Constraints

- Run `cargo fmt` in `src-tauri` before every commit.
- Rust tests: `cd src-tauri && cargo test`. Frontend tests: `bun run test`. Type check: `bun run check`.
- No alias for the old slot rule name. `one_variant_per_stage` must be rejected after Task 1.
- Don't edit older docs under `docs/superpowers/specs|plans` except this plan and its spec.
- `packs/ffxiv-zodiac.yaml` must still load with no problems after every task (the `validate.rs` tests that load it cover this).

## Review Focus

1. **A stage with groups:** "Mark all done" must complete grouped objectives too, keyed by their group id (not `""`). Covered in Task 4 `plan_completion_includes_groups`.
2. **A counter or gauge with no `target`:** its max is 0, matching `set_objective`. It must not be set to 1 or skipped in a way that errors. Covered in Task 4 `plan_completion_untargeted_counter_is_zero`.
3. **A variant that isn't in this tracker** (stale panel, or a variant removed from the tracker): `complete_stage` must error, not write rows. Covered in Task 4 `plan_completion_rejects_variant_not_in_tracker`.
4. **The button on an already complete cell, or with `progress` null:** disabled, and it never calls the callback. Covered in Task 5.
5. **A failed `complete_stage` call:** the store keeps the old view and shows the error, the same as `update`. Covered in Task 5 store test.

---

### Task 1: Rename slot rule to `variants`

**Files:**
- Modify: `src-tauri/src/pack.rs` (`SlotRule`)
- Modify: `src-tauri/src/validate.rs` (`SLOT_RULES`, hint text, tests at ~443, 463, 526-535, 636, 919)
- Modify: `src-tauri/src/ops.rs` (`MINI` fixture ~875)
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/diff.rs`, `src-tauri/src/view.rs` (fixtures using `SlotRule::OneVariantPerStage`)
- Modify: `packs/ffxiv-zodiac.yaml:6`

**Interfaces:**
- Produces: `SlotRule::Variants` (serde `variants`), replacing `SlotRule::OneVariantPerStage`.

- [ ] **Step 1: Update the tests first.** In `validate.rs` tests, replace `one_variant_per_stage` with `variants` in the fixtures. Change `unknown_slot_rule_explains_itself` to replace `"slot_rule: variants"` with `"slot_rule: per_character"`, with the hint `"This version of Hermes only knows variants. The pack may need a newer Hermes."`. Add `old_slot_rule_name_is_rejected`: `minimal().replace("slot_rule: variants", "slot_rule: one_variant_per_stage")` gives one problem at `(5, "slot_rule")`. Assert `pack.slot_rule == SlotRule::Variants` where `OneVariantPerStage` was used.
- [ ] **Step 2: Run** `cd src-tauri && cargo test`. Expected: compile error, because `SlotRule::Variants` doesn't exist.
- [ ] **Step 3: Implement.** Rename the variant to `Variants`, set `SLOT_RULES` to `&["variants"]`, update every fixture listed above, and change `packs/ffxiv-zodiac.yaml` to `slot_rule: variants`. Check with `grep -rn one_variant_per_stage src-tauri packs src` that nothing remains except the `old_slot_rule_name_is_rejected` test.
- [ ] **Step 4: Run** `cargo test`. Expected: all pass.
- [ ] **Step 5: Commit.** Run `cargo fmt`, then `git commit -m "feat!: rename slot_rule one_variant_per_stage to variants"`.

### Task 2: Remove `duties` and `duty`

**Files:**
- Modify: `src-tauri/src/pack.rs` (drop `Pack.duties` and `Objective.duty`)
- Modify: `src-tauri/src/validate.rs` (remove the duty reference check ~300-310 and its test ~905-915)
- Modify: fixtures in `diff.rs`, `view.rs`, `commands.rs` (`duty: None`, `duties: HashMap::new()`)
- Modify: `packs/ffxiv-zodiac.yaml` (delete the `duties:` block and all 49 `duty:` lines)

- [ ] **Step 1: Write the failing test** in `validate.rs`: `duties_key_is_rejected`. Parse `minimal()` with `"duties:\n  d: D\n"` inserted before `stages:`. Expect one problem whose path is `duties` (an unknown field). Also `duty_on_objective_is_rejected`: add `    duty: d\n` under the `o1` objective. Expect one problem at `stages[0].objectives[0].duty`. Match the exact path and message format of the existing unknown-field test.
- [ ] **Step 2: Run** `cargo test duties_key_is_rejected duty_on_objective`. Expected: FAIL (both parse fine today).
- [ ] **Step 3: Implement.** Remove the fields, the check and the old test, fix the fixtures, and strip the pack. Check with `grep -n "dut" packs/ffxiv-zodiac.yaml src-tauri/src/*.rs` that only the two new tests remain.
- [ ] **Step 4: Run** `cargo test`. Expected: all pass, including the tests that load the zodiac pack.
- [ ] **Step 5: Commit.** Run `cargo fmt`, then `git commit -m "feat!: remove duties from the pack format"`.

### Task 3: Remove `items` from the pack format

**Files:**
- Modify: `src-tauri/src/pack.rs` (drop `Pack.items`, `Item`, `ItemCost`, `Cost.item`. `Cost.currency: String` is now required)
- Modify: `src-tauri/src/validate.rs` (drop the duplicate-item-id check ~169, simplify `check_costs` ~317 away entirely if it has no rule left, and drop the item tests ~490-510, 819-833, 859)
- Modify: `src-tauri/src/view.rs` (drop `ItemMap` and the `items` parameters. `CostLine` = `{ label, qty }`, where label is the currency. Update the tests ~340-360, 640-665)
- Modify: fixtures in `diff.rs`, `commands.rs`
- Modify: `src/lib/types.ts` (`CostLine` = `{ label: string; qty: number }`)
- Modify: `src/lib/components/StageDetailPanel.svelte` (cost rows stop rendering `whereTo`; objective rows keep it)
- Modify: `src/lib/components/StageDetailPanel.test.ts` (the "shows each material's source and note" test becomes "shows each material's label and qty")
- Modify: `packs/ffxiv-zodiac.yaml` (delete the `items:` block)

**Interfaces:**
- Produces: `Cost { currency: String, qty: u32 }`, `CostLine { label: String, qty: u32 }`. `build_tracker_view(tracker_id, pack, variant_ids, progress)` has the same signature.

- [ ] **Step 1: Write the failing tests.** In `validate.rs`: `items_key_is_rejected` (an `items:` list before `stages:` gives one problem at path `items`). Also `cost_without_currency_is_rejected` (add `  costs:\n  - qty: 3\n` to stage `s1`; expect one problem mentioning `currency` at `stages[0].costs[0]`). In `view.rs`: change the materials test to assert `CostLine { label: "poetics", qty: 60 }` with no source or note fields.
- [ ] **Step 2: Run** `cargo test`. Expected: compile errors or failures.
- [ ] **Step 3: Implement** the Rust removals listed above, then the frontend type, the panel change and the panel test update.
- [ ] **Step 4: Run** `cargo test`, `bun run test` and `bun run check`. Expected: all pass, with no type errors.
- [ ] **Step 5: Commit.** Run `cargo fmt`, then `git commit -m "feat!: remove items from the pack format"`.

### Task 4: `complete_stage` backend command

**Files:**
- Modify: `src-tauri/src/db.rs` (add `set_progress_many`)
- Modify: `src-tauri/src/commands.rs` (add `plan_completion` and the `complete_stage` command)
- Modify: `src-tauri/src/lib.rs` (register `commands::complete_stage` next to `set_objective`)

**Interfaces:**
- Produces:
  - `db::set_progress_many(pool: &SqlitePool, tracker_id: &str, variant_id: &str, stage_id: &str, writes: &[(String, String, i64)]) -> Result<(), sqlx::Error>`. Each write is `(group_id, objective_id, value)`, with group id `""` for ungrouped objectives. Everything runs in one transaction (`pool.begin()`), using the same upsert SQL as `set_progress`.
  - `fn plan_completion(pack: &Pack, variant_ids: &[String], progress: &ProgressMap, variant_id: &str, stage_id: &str) -> Result<Vec<(String, String, i64)>, String>`. This is a pure function, so it is testable without `State`. Use whatever type `get_progress_map` returns as `ProgressMap`. It returns an error when:
    - the stage isn't in the pack: `"stage not found"`
    - `variant_id` isn't in `variant_ids`: `"variant not in tracker"`
    - the variant skips the stage: `"{variant_id} skips stage {stage_id}"`, the same as `set_objective`
    - the cell is locked: `"stage {stage_id} is locked for {variant_id}"`
    
    To decide locked, call `view::build_tracker_view` and read that stage's `per_variant` entry. Don't duplicate the unlock logic. Otherwise it returns one write per objective (ungrouped, then each group's): a check gets 1, and a counter or gauge gets `target.unwrap_or(0)`.
  - `#[tauri::command] pub async fn complete_stage(state: State<'_, AppState>, tracker_id: String, variant_id: String, stage_id: String) -> Result<TrackerView, String>`. It loads the tracker, pack, variant ids and progress the same way `set_objective` does, then calls `plan_completion` and `set_progress_many`, and returns the rebuilt view.

- [ ] **Step 1: Write the failing tests.**
  - In `db.rs`: `set_progress_many_writes_all`. Write two rows (one grouped `("g","x",3)`, one `("","a",1)`) and assert both are in `get_progress_map` and `len() == 2`. Then call it again with `("","a",0)` and assert the value is upserted to 0.
  - In `commands.rs` tests (extend `pack()` or add a second fixture with a stage `s2` that `requires: s`, a group `g` with a counter `x` with `target: Some(3)`, and a counter `u` with `target: None`):
    - `plan_completion_sets_every_objective_to_max`: stage `s` returns `[("", "a", 1), ("", "b", 1), ("", "c", 1)]`.
    - `plan_completion_includes_groups`: the stage with group `g` contains `("g", "x", 3)`.
    - `plan_completion_untargeted_counter_is_zero`: contains `("", "u", 0)`.
    - `plan_completion_rejects_skipped`: a variant with `skip_stages: ["s"]` gives `Err("WAR skips stage s")`, using that variant's id.
    - `plan_completion_rejects_locked`: `s2` with empty progress gives `Err("stage s2 is locked for PLD")`.
    - `plan_completion_rejects_variant_not_in_tracker`: `variant_ids = ["PLD"]` with variant `WAR` gives `Err("variant not in tracker")`.
- [ ] **Step 2: Run** `cargo test set_progress_many plan_completion`. Expected: compile error (functions missing).
- [ ] **Step 3: Implement** `set_progress_many`, `plan_completion` and `complete_stage`, and register the command in `lib.rs`.
- [ ] **Step 4: Run** `cargo test`. Expected: all pass.
- [ ] **Step 5: Commit.** Run `cargo fmt`, then `git commit -m "feat: complete_stage command marks a whole stage done"`.

### Task 5: "Mark all done" button

**Files:**
- Modify: `src/lib/api.ts` (add `completeStage`)
- Modify: `src/lib/trackerStore.svelte.ts` (add `completeStage`)
- Modify: `src/lib/trackerStore.test.ts`
- Modify: `src/lib/components/StageDetailPanel.svelte` (add the `onCompleteAll` prop and the button in `<header>` next to the `<h2>`)
- Modify: `src/lib/components/StageDetailPanel.test.ts`
- Modify: `src/routes/tracker/[id]/+page.svelte` (pass `onCompleteAll`)

**Interfaces:**
- Consumes: the Tauri command `complete_stage` with args `{ trackerId, variantId, stageId }`, which returns `TrackerView`.
- Produces:
  - `completeStage(trackerId: string, variantId: string, stageId: string): Promise<TrackerView>` in `api.ts`
  - `store.completeStage(variantId: string, stageId: string): Promise<void>`. It behaves like `update`: it clears the error, replaces `view` with the result, and on failure sets `error = String(e)` and leaves `view` unchanged.
  - The `StageDetailPanel` prop `onCompleteAll?: () => void`. The button is rendered only when the prop is given.

- [ ] **Step 1: Write the failing tests.**
  - In `trackerStore.test.ts`: `completeStage replaces the view`. Mock `api.completeStage` to resolve `updatedView`, then assert it was called with `("t1", "PLD", "relic")` and that `store.view` is `updatedView`. Also `completeStage keeps the view on error`: mock a rejection with `"boom"`, then assert `store.view` is still `baseView` and `store.error` contains `"boom"`.
  - In `StageDetailPanel.test.ts`:
    - `mark all done calls onCompleteAll`: with `progress: {done: 0, total: 1}`, clicking the button named "Mark all done" calls `onCompleteAll` once.
    - `mark all done is disabled when complete`: with `progress: {done: 1, total: 1}`, the button is disabled.
    - `mark all done is disabled without progress`: with `progress: null`, the button is disabled.
    - `no mark all done without the callback`: `queryByRole("button", { name: "Mark all done" })` is null.
- [ ] **Step 2: Run** `bun run test`. Expected: the new tests FAIL.
- [ ] **Step 3: Implement.** Add the api wrapper and the store method. Add the panel button, labelled "Mark all done", using the panel's existing button styles and disabled when `!progress || progress.done >= progress.total`. On the page, pass `onCompleteAll={() => selected && store.completeStage(selected.variantId, selected.stageId)}`.
- [ ] **Step 4: Run** `bun run test` and `bun run check`. Expected: all pass, with no type errors.
- [ ] **Step 5: Commit.** `git commit -m "feat: mark all done button in the stage panel"`
