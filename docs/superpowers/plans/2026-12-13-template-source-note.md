# Templating in objective source and note Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Resolve `{path}` templates in objective `source` and `note` against the variant's attrs, like `name` already is.

**Architecture:** `build_objective_view` in `src-tauri/src/view.rs` already calls `pack::resolve_template` for the label; apply the same call to `source` and `note`. Nothing else changes.

**Tech Stack:** Rust (Tauri backend), serde_json `Value` attrs.

**Spec:** `docs/superpowers/specs/2026-12-13-template-source-note-design.md`

## Global Constraints

- Unresolved `{path}` stays literal in the output, exactly as for `name`.
- No change to the pack format, validator (`validate.rs`), diff (`diff.rs`) or frontend.
- Run `cargo fmt` in `src-tauri` before every commit.

## Review Focus

- A variant whose attrs lack the path: source/note show `{path}` literally, not empty or `None`. Covered by the test below.
- An objective with no source/note: stays `None`, not `Some("")`. Covered by existing tests (`two_stage_pack` objectives have `None`); the new test asserts it too.
- Two variants on the same objective get their own values. Covered by the test below.
- Plain text with no braces passes through unchanged. Already covered by `resolve_template` tests in `pack.rs`.
- Grouped objectives: they go through the same `build_objective_view`, so no separate test.

---

### Task 1: Resolve source and note templates

**Files:**
- Modify: `src-tauri/src/view.rs:153-154` (`build_objective_view`)
- Test: `src-tauri/src/view.rs` (tests module)

**Interfaces:**
- Consumes: `pack::resolve_template(template: &str, attrs: &HashMap<String, Value>) -> String` (exists).
- Produces: nothing new; `ObjectiveView.source` / `.note` keep type `Option<String>`.

- [ ] **Step 1: Write the failing test** `source_and_note_resolve_per_variant` in the view.rs tests module

Build on `two_stage_pack()`: give PLD attrs `quests = {"c1": {"source": "Ul'dah - Mylla", "note": "Mylla (9.4, 12.0)"}}` (via `serde_json::json!`), leave WAR's attrs empty, set `stages[0].objectives[0].source = Some("{quests.c1.source}")` and `.note = Some("{quests.c1.note}")`, and `stages[1].objectives[0]` keeps `source: None, note: None`. Build the view for `["PLD", "WAR"]` with empty progress and assert:

```rust
let pld = &view.stages[0].per_variant[0].objectives[0];
assert_eq!(pld.source.as_deref(), Some("Ul'dah - Mylla"));
assert_eq!(pld.note.as_deref(), Some("Mylla (9.4, 12.0)"));
let war = &view.stages[0].per_variant[1].objectives[0];
assert_eq!(war.source.as_deref(), Some("{quests.c1.source}"));
assert_eq!(war.note.as_deref(), Some("{quests.c1.note}"));
let none = &view.stages[1].per_variant[0].objectives[0];
assert_eq!(none.source, None);
assert_eq!(none.note, None);
```

- [ ] **Step 2: Run it and see it fail**

Run: `cd src-tauri && cargo test source_and_note_resolve_per_variant`
Expected: FAIL — PLD source is `Some("{quests.c1.source}")`.

- [ ] **Step 3: Implement**

In `build_objective_view`, set `source` and `note` to `objective.<field>.as_deref().map(|s| resolve_template(s, &variant.attrs))`.

- [ ] **Step 4: Run all backend tests**

Run: `cd src-tauri && cargo test`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
cd src-tauri && cargo fmt && cd ..
git add src-tauri/src/view.rs docs/superpowers/specs/2026-12-13-template-source-note-design.md docs/superpowers/plans/2026-12-13-template-source-note.md
git commit -m "feat: resolve templates in objective source and note"
```
