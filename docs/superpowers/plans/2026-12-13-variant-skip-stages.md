# Per-variant skipped stages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a pack variant list stages it skips. For that variant a skipped stage is empty, counts toward no total, and satisfies `requires`.

**Architecture:** A new `skip_stages` field on `Variant`, validated in `validate.rs`. `build_tracker_view` marks skipped cells, treats them as completed, and hides rows that every selected variant skips. `set_objective` refuses writes to skipped cells. `diff_packs` reports skip changes as locking changes. The grid renders a skipped cell as an empty, non-clickable `<td>`.

**Tech Stack:** Rust (serde, serde_yaml), Tauri 2, SvelteKit + Svelte 5, vitest + @testing-library/svelte.

**Spec:** `docs/superpowers/specs/2026-12-13-variant-skip-stages-design.md`

## Global Constraints

- The YAML key is `skip_stages` (a list of stage ids, default empty). It is a reserved variant key: it must not end up in `Variant.attrs`.
- Saved progress is never deleted. Skipping only hides it.
- Run `cargo fmt` in `src-tauri` before every commit.
- Rust tests: `cd src-tauri && cargo test`. Frontend: `bun run test` and `bun run check`.

## Review Focus

1. **Progress saved before a stage became skipped:** the cell must show `0/0` and stay skipped, not count that progress, and the progress must come back once the skip is removed. Test: `skipped_cell_ignores_saved_progress` (Task 2).
2. **`skip_stages: arr-1-30` written as a string instead of a list:** the pack must fail to load with one problem, not panic or load with the skip ignored. Test: `skip_stages_must_be_a_list` (Task 1).
3. **A template like `{skip_stages}`, or a pack that reads attrs:** `skip_stages` must not leak into `attrs`. Test: `skip_stages_is_not_an_attr` (Task 1).
4. **A chain of skipped stages** (a job that starts at 50 skips `1-30` and `30-50`): the first stage it doesn't skip is unlocked, because each skipped stage's own requirement is met by the skipped stage before it. Test: `chain_of_skipped_stages_unlocks_the_next` (Task 2).
5. **A row where one variant is skipped and the other is locked:** the row shows as locked, because the skipped variant doesn't count. Test: `row_locked_ignores_skipped_variants` (Task 2).

---

### Task 1: `skip_stages` in the pack format, with validation

**Files:**
- Modify: `src-tauri/src/pack.rs` (`Variant`, around line 29)
- Modify: `src-tauri/src/validate.rs` (`check_rules`, around lines 130–180; tests module)
- Modify: every `Variant { … }` literal in tests: `src-tauri/src/view.rs:318,322`, `src-tauri/src/diff.rs:223,369`, `src-tauri/src/commands.rs:315`. Add `skip_stages: vec![]` to each.

**Interfaces:**
- Produces: `Variant.skip_stages: Vec<String>` (`#[serde(default)]`, declared before the flattened `attrs`), and `impl Variant { pub fn skips(&self, stage_id: &str) -> bool }`.

- [ ] **Step 1: Write the failing tests** in the `validate.rs` tests module, using `minimal()`, `STAGE2`, `only`, `assert_problem` and `line_of`:

```rust
#[test]
fn parses_skip_stages() {
    let text = format!("{}{STAGE2}", minimal()).replace("- id: A\n", "- id: A\n  skip_stages: [s1]\n");
    let pack = parse_pack(&text).unwrap();
    assert_eq!(pack.variants[0].skip_stages, vec!["s1".to_string()]);
    assert!(pack.variants[0].skips("s1"));
    assert!(!pack.variants[0].skips("s2"));
}

#[test]
fn skip_stages_is_not_an_attr() {
    let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: [s1]\n  colour: red\n");
    let pack = parse_pack(&text).unwrap();
    assert!(!pack.variants[0].attrs.contains_key("skip_stages"));
    assert!(pack.variants[0].attrs.contains_key("colour"));
}

#[test]
fn skip_stages_unknown_stage() {
    let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: [s9]\n");
    assert_problem(
        &only(&text),
        r#"Variant "A" skips "s9", which isn't a stage"#,
        "variants[0].skip_stages[0]",
        line_of(&text, "skip_stages"),
    );
}

#[test]
fn skip_stages_duplicate() {
    let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: [s1, s1]\n");
    assert_problem(
        &only(&text),
        r#"Variant "A" skips "s1" twice"#,
        "variants[0].skip_stages[1]",
        line_of(&text, "skip_stages"),
    );
}

#[test]
fn skip_stages_must_be_a_list() {
    let text = minimal().replace("- id: A\n", "- id: A\n  skip_stages: s1\n");
    assert!(parse_pack(&text).is_err());
}
```

- [ ] **Step 2: Run them to see them fail.** `cd src-tauri && cargo test skip_stages`. Expected: a compile error, because there's no field `skip_stages` on `Variant`.

- [ ] **Step 3: Implement.** Add the field and `skips` in `pack.rs`, and add `skip_stages: vec![]` to every test `Variant` literal. In `check_rules`, after the `check_unique` for variants, loop over each variant's `skip_stages` and report:
  - an unknown id: message `Variant "{v}" skips "{id}", which isn't a stage`, hint `Use the id of a stage listed under stages.`;
  - the second and later use of an id: message `Variant "{v}" skips "{id}" twice`, no hint.

  Both go at path `variants[{vi}].skip_stages[{j}]`. If `skip_stages_must_be_a_list` fails with a panic instead of an `Err`, fix it so the serde error becomes a problem; the existing serde-error path should already handle this.

- [ ] **Step 4: Run all Rust tests.** `cd src-tauri && cargo test`. Expected: all pass. That includes `parses_the_zodiac_pack`, because the zodiac pack has no `skip_stages`.

- [ ] **Step 5: Commit.** `cargo fmt`, then `git commit -am "feat: skip_stages on pack variants"`.

---

### Task 2: Skipped cells in the tracker view, and refusing writes to them

**Files:**
- Modify: `src-tauri/src/view.rs` (`VariantStageProgress` around line 49, `build_tracker_view` around lines 214–285, tests)
- Modify: `src-tauri/src/commands.rs` (`set_objective`, around line 214)

**Interfaces:**
- Consumes: `Variant::skips(&self, stage_id: &str) -> bool` (Task 1).
- Produces: `VariantStageProgress.skipped: bool`, serialized as `skipped`.

- [ ] **Step 1: Write the failing tests** in `view.rs` tests. Build on `two_stage_pack()` (stage_b requires stage_a) and set `pack.variants[1].skip_stages = vec!["stage_a".into()]` (WAR skips stage_a). Add a small helper `cell(view, stage_idx, variant) -> &VariantStageProgress`.
  - `skipped_cell_is_empty_and_unlocks_the_next`: with no progress, WAR's stage_a cell has `skipped == true`, `locked == false`, `progress` `0/0`, and no objectives. WAR's stage_b cell has `locked == false`. PLD's stage_b cell has `locked == true`.
  - `skipped_cell_ignores_saved_progress`: insert progress `("WAR","stage_a","","obj_a") = 1`. WAR's stage_a cell is still `0/0` and skipped. Remove the skip from the pack, rebuild, and the cell shows `1/1`.
  - `chain_of_skipped_stages_unlocks_the_next`: add a third stage `stage_c` that requires `stage_b`, and have WAR skip `stage_a` and `stage_b`. WAR's stage_c cell has `locked == false`.
  - `row_locked_ignores_skipped_variants`: WAR skips `stage_b` instead; nobody has progress. On stage_b, PLD is locked and WAR is skipped, so `view.stages[1].locked == true`.
  - `skipped_middle_stage_waits_for_the_one_before`: add `stage_c` (requires `stage_b`), and have WAR skip only `stage_b`. With no progress, WAR's stage_c has `locked == true`. With `("WAR","stage_a","","obj_a") = 1`, WAR's stage_c has `locked == false`.
  - `stage_skipped_by_every_variant_is_hidden`: both PLD and WAR skip stage_a, so `view.stages.len() == 1` and `view.stages[0].id == "stage_b"`, which is unlocked for both. With only WAR skipping, `len() == 2`.
  - `skipped_cells_add_nothing_to_overall_progress`: WAR skips stage_a, no progress, so `overall_progress(&view)` is `0/3` (PLD stage_a, PLD stage_b, WAR stage_b: one step each).

- [ ] **Step 2: Run them to see them fail.** `cd src-tauri && cargo test view::`. Expected: a compile error, because there's no field `skipped`.

- [ ] **Step 3: Implement in `build_tracker_view`.** For each variant, compute `skipped = variant.skips(&stage.id)`. Compute `locked` from `requires` exactly as today, for every cell. If it's skipped: push the stage id into `done_stages` only when that requirement is met (`!locked`), and emit `{ skipped: true, locked: false, progress: 0/0, objectives: vec![] }`. Don't call `flatten_objectives`. Otherwise, emit what it emits today with `skipped: false`. Row `locked` = there's at least one non-skipped cell, and every non-skipped cell is locked. Drop the stage from `stages` when `per_variant` isn't empty and every cell is skipped (`filter` after the `map`, so the completed-set bookkeeping still runs for hidden stages). Update the doc comment on `StageView.locked` to say "every variant that doesn't skip it".

- [ ] **Step 4: Refuse the write in `set_objective`.** After finding `stage`, if `pack.variants.iter().find(|v| v.id == variant_id).is_some_and(|v| v.skips(&stage_id))`, return `Err(format!("{variant_id} skips stage {stage_id}"))` before any database write. No unit test, because the command needs app state. The view tests and Task 4 (the cell can't be clicked) cover the path that matters.

- [ ] **Step 5: Run all Rust tests.** `cd src-tauri && cargo test`. Expected: all pass, including `summary_*` in commands.rs (the summary percentages now ignore skipped cells automatically).

- [ ] **Step 6: Commit.** `cargo fmt`, then `git commit -am "feat: skipped stages in the tracker view"`.

---

### Task 3: Skip changes count as locking changes on pack update

**Files:**
- Modify: `src-tauri/src/diff.rs` (`locking_changed`, around line 142; tests)

**Interfaces:**
- Consumes: `Variant.skip_stages` (Task 1).
- Produces: no new names. `PackDiff.locking_changed` now also lists stages whose skipping changed.

- [ ] **Step 1: Write the failing test** `skip_change_is_locking_change`. `old` = `pack(vec![stage("s1",…), stage("s2",…)])`; `new` = the same, with `new.variants[0].skip_stages = vec!["s1".into()]`. Assert `d.locking_changed == vec!["Stage s1".to_string()]` and `d.affects_progress()`. Then add a second variant `v2` with `skip_stages: ["s2"]` to `new` only: `locking_changed` is still `["Stage s1"]`, because a variant that is new is reported as a variant added and isn't compared.

- [ ] **Step 2: Run it to see it fail.** `cd src-tauri && cargo test diff::`. Expected: FAIL, because `locking_changed` is empty.

- [ ] **Step 3: Implement.** In the `locking_changed` filter, a stage that exists in both packs also counts when, for some variant id present in both `old.variants` and `new.variants`, `old_variant.skips(id) != new_variant.skips(id)`. Each stage appears at most once, by `name`, in stage order, like today.

- [ ] **Step 4: Run all Rust tests.** `cd src-tauri && cargo test`. Expected: all pass.

- [ ] **Step 5: Commit.** `cargo fmt`, then `git commit -am "feat: skip changes count as unlock-rule changes"`.

---

### Task 4: An empty, non-clickable grid cell for skipped stages

**Files:**
- Modify: `src/lib/types.ts` (`VariantStageProgress`, around line 36)
- Modify: `src/lib/components/TrackerGrid.svelte` (the cell `<td>`, around lines 162–178; styles)
- Modify: `src/lib/components/TrackerGrid.test.ts`, plus the other TS fixtures that build `VariantStageProgress` (`AppHeader.test.ts`, `trackerStore.test.ts`): add `skipped: false`.

**Interfaces:**
- Consumes: `skipped` on each cell from the backend (Task 2).
- Produces: `VariantStageProgress.skipped: boolean` in TS, with a doc comment: "The variant skips this stage: no steps, and nothing to show."

- [ ] **Step 1: Write the failing test** in `TrackerGrid.test.ts`, `"a skipped cell is empty and not clickable"`. The view has a stage `arr-1-30` with PLD `{ skipped: false, locked: false, progress: 2/5 }` and WAR `{ skipped: true, locked: false, progress: 0/0 }`. Assert:
  - `screen.getAllByRole("button", { name: /\d+\/\d+/ })` has length 1 (only PLD's chip);
  - `screen.queryByText("0/0")` is null;
  - WAR's `<td>` (`container.querySelectorAll("tbody td")[1]`) has class `skipped` and contains no `button`.

- [ ] **Step 2: Run it to see it fail.** `bun run test TrackerGrid`. Expected: FAIL, because a `0/0` button is rendered.

- [ ] **Step 3: Implement.** Add `skipped: boolean` to the type. In the grid, when `cell.skipped`, render the `<td class="skipped">` (keep the `dragging` class and `animate:flip`) with no chip inside. Style it as plainly empty. It must not look like the dashed `.chip.empty` or the `.chip.locked` style. Add `skipped: false` to existing TS fixtures until `bun run check` reports no new errors.

- [ ] **Step 4: Run the frontend checks.** `bun run test` and `bun run check`. Expected: all tests pass, and there are no new type errors compared with `main`.

- [ ] **Step 5: Manual check** with the `run` skill. Write a throwaway pack with two variants, where one skips the first of two chained stages. Create a tracker with both variants and confirm: the skipped cell is empty and does nothing when clicked, the next stage is open for that variant, and the header total excludes the skipped stage. Then create a tracker with only the skipping variant and confirm the row is hidden. Don't commit the throwaway pack.

- [ ] **Step 6: Commit.** `git commit -am "feat: empty grid cell for skipped stages"`.
