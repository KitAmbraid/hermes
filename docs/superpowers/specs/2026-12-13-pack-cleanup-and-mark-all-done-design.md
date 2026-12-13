# Pack cleanup, `slot_rule: variants`, and "Mark all done"

Three small, independent changes.

## 1. Zodiac pack cleanup

**Why:** the pack carries data the app never shows, which makes it harder to read and maintain.

- Remove the `duties:` map and every objective's `duty:` key from `packs/ffxiv-zodiac.yaml`.
- Remove `duty` from the pack format: drop `Pack.duties` and `Objective.duty` in `pack.rs`, the
  "refers to duty … which isn't in duties" check in `validate.rs`, and the tests and fixtures that use them.
  Packs that still contain `duties:` or `duty:` are then rejected as unknown fields, which is intended.
- Remove the `items:` list from the zodiac pack. No cost references any of its items, and each one would be used only once.
- **Non-goal:** changing `items` in the pack format. `items` and cost `item:` stay supported until a
  future `data` field (which objectives can reference) replaces them. That is a separate design.

## 2. Rename `slot_rule: one_variant_per_stage` → `slot_rule: variants`

**Why:** the old name is clearer as just `variants`. Only the owner has the pack installed, so there is **no alias**.

- `SlotRule::OneVariantPerStage` → `SlotRule::Variants` (serialised as `variants`).
- Update the "only knows …" hint in `validate.rs`, the `SLOT_RULES` list, test fixtures (`validate.rs`, `ops.rs`), and
  the zodiac pack.
- Earlier specs and plans in `docs/` are left as written. They are history.

## 3. "Mark all done" in the stage detail panel

**Why:** finishing a stage you've already done in game currently takes one click per step.

**Placement (decided):** a "Mark all done" button in `StageDetailPanel`, next to the stage title and progress bar.
It is not on the grid cell, where it would be too easy to hit by accident.

**Behaviour:**
- Sets every objective in the stage (ungrouped and in groups) to its maximum: a check goes to 1, and a counter or gauge goes to its `target`
  (an objective with no target goes to 0, the same max that `set_objective` enforces).
- Disabled when the cell is already complete. The panel is only ever open for cells that are neither locked nor skipped.
- No confirmation. Steps can still be lowered one at a time.

**Approaches considered:**
- **New backend command `complete_stage` (chosen):** one call writes the whole stage in a single transaction and returns
  the rebuilt `TrackerView`, so the stages it unlocks update at once and a failure can't leave the stage half done.
- Looping over `set_objective` from the frontend: no new Rust, but N round trips and view rebuilds, and a
  failure partway through leaves the stage half done. Rejected.

**Shape:**
- Rust: `complete_stage(tracker_id, variant_id, stage_id) -> TrackerView` in `commands.rs`, registered in `lib.rs`.
  It rejects a skipped variant/stage (same error as `set_objective`) and a locked stage, so the backend doesn't trust the UI.
  The DB write is one transaction setting progress for every objective. The builder decides how: a new `db` helper,
  or reusing `set_progress` inside a transaction.
- Frontend: `api.ts` wrapper; `trackerStore.completeStage(variantId, stageId)` alongside `update`;
  `StageDetailPanel` gets an `onCompleteAll` prop and the button; the tracker page wires them together.
- Tests: Rust tests for complete_stage (sets all to max including groups, rejects skipped, rejects locked);
  component test for the button (calls the callback, disabled when complete); a store test.

## Left to the builder

The button's exact styling (it should follow the panel's existing button styles), how the "locked" check reuses
the view's unlock logic, and how the transaction is structured.
