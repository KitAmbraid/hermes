# Counter-weighted Stage Progress Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A cell's progress fraction counts units (a check is worth 1, a counter is worth its target and its value counts toward done) instead of complete steps.

**Architecture:** One change in `build_tracker_view` (`src-tauri/src/view.rs`), where each cell's `Fraction` is computed. Every consumer reads that `Fraction`: grid, kanban, stage panel, header total (`overall_progress`) and the Trackers page `percent_done` (`commands.rs` `summarize`). None of them changes.

**Tech Stack:** Rust (Tauri backend), `cargo test`.

**Spec:** `docs/superpowers/specs/2026-12-21-counter-weighted-progress-design.md`

## Global Constraints

- `done = Σ value`, `total = Σ max`, where `max` is 1 for a check and `target` for a counter.
- Completion must stay the same: a stage counts as completed (for unlocking) exactly when every step is at its max.
- No frontend changes.
- Run `cargo fmt` in `src-tauri` before committing.

## Review Focus

- A stored counter value above its target (target lowered by a pack update) must not push `done` past `total`. Covered by the updated `stored_value_above_target_is_capped`.
- Group objectives (`stage.groups[].objectives`) are weighted the same as top-level ones. `flatten_objectives` already includes them, so summing over `objectives` covers them. No extra test.
- A partly filled counter must not mark the stage completed or unlock the next stage. Covered by the new test's lock assertion.
- The Trackers page percentage is weighted too, through `overall_progress`. Its existing tests use checks only and stay green. No extra test.
- A skipped cell stays `0/0`. Already covered by `skipped_cell_ignores_saved_progress`.

---

### Task 1: Weight cell progress by counter targets

**Files:**
- Modify: `src-tauri/src/view.rs:278-279` (the `done`/`total` computation in `build_tracker_view`), plus a helper next to `is_complete` (`view.rs:97`)
- Test: `src-tauri/src/view.rs` (`mod tests`)

**Interfaces:**
- Consumes: `ObjectiveView { value: u32, target: Option<u32>, .. }`. `value` is already capped at the step's max. `target` is `None` for checks and `Some(t)` for counters.
- Produces: `fn objective_max(objective: &ObjectiveView) -> u32`. It returns `target.unwrap_or(1)`, and `is_complete` becomes `objective.value >= objective_max(objective)`.

- [ ] **Step 1: Write the failing test** in `mod tests` (after `overall_progress_sums_all_cells`)

```rust
#[test]
fn counter_counts_its_value_and_target() {
    let mut pack = two_stage_pack();
    pack.stages[1].requires = vec![];
    pack.stages[1].objectives[0].target = Some(3);
    let mut check = pack.stages[0].objectives[0].clone();
    check.id = "obj_check".into();
    pack.stages[1].objectives.insert(0, check);
    pack.stages.push(Stage {
        id: "stage_c".into(),
        name: "Stage C".into(),
        objectives: vec![pack.stages[0].objectives[0].clone()],
        groups: vec![],
        costs: vec![],
        requires: vec!["stage_b".into()],
        ordered: false,
    });
    let ids = vec!["PLD".to_string()];
    let progress = HashMap::from([
        done("PLD", "stage_b", "obj_check"),
        (("PLD".into(), "stage_b".into(), "".into(), "obj_b".into()), 2),
    ]);

    let view = build_tracker_view("t1", &pack, &ids, &progress, &Notes::new());
    let b = cell(&view, "stage_b", "PLD");
    assert_eq!((b.progress.done, b.progress.total), (3, 4));
    assert!(cell(&view, "stage_c", "PLD").locked, "2/3 counter is not complete");
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cd src-tauri && cargo test --lib view::tests::counter_counts_its_value_and_target`
Expected: FAIL, `left: (1, 2)` vs `right: (3, 4)`.

- [ ] **Step 3: Implement**

Add `objective_max` (see Interfaces) and rewrite `is_complete` to use it. In `build_tracker_view`, compute `done` as the sum of `o.value` and `total` as the sum of `objective_max(o)` over `objectives`. Leave the `if !locked && done == total` completion check as it is.

- [ ] **Step 4: Update existing tests whose expected fractions change**

In `src-tauri/src/view.rs` `mod tests`:
- `skipped_cells_add_nothing_to_overall_progress`: `(0, 3)` → `(0, 5)` (PLD a 1 + PLD b 2 + WAR b 2).
- `each_variant_gets_independent_progress_and_cost_lines`: `pld.progress.done` `0` → `1`. Update the comment to say a counter at 1 of 2 counts 1.
- `stored_value_above_target_is_capped`: `cell.progress.done` `1` → `2`, and add `assert_eq!(cell.progress.total, 2);`.
- `overall_progress_sums_all_cells`: `overall.total` `4` → `6` (`done` stays 1).
- `started_is_true_for_any_value_above_zero`: `b.progress.done` `0` → `1`.

- [ ] **Step 5: Run the full backend suite**

Run: `cd src-tauri && cargo test`
Expected: all pass, including `commands::tests::summary_*` (check-only fixtures, unchanged).

- [ ] **Step 6: Run the frontend tests** (to confirm no fixture depends on backend output)

Run: `npm test`
Expected: all pass, with no changes.

- [ ] **Step 7: Format and commit**

```bash
cd src-tauri && cargo fmt && cd ..
git add src-tauri/src/view.rs
git commit -m "feat: weight stage progress by counter targets"
```
