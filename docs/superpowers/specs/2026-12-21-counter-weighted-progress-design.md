# Counter-weighted stage progress — design

## Intent

A stage's progress fraction counts steps: a counter step is worth 1, whatever its
target. A stage with a ticked check and a counter at 2/3 shows **1/2**. It should
count units instead: a check is worth 1, a counter is worth its target, and its
current value counts toward done. The same stage should show **3/4**.

## Goals

- Each variant-stage cell's `progress` is `done = Σ value`, `total = Σ max`, where
  `max` is 1 for a check and `target` for a counter.
- Every view that reads `progress` (grid cell, kanban card, stage detail panel,
  header overall total) picks this up with no frontend change.

## Non-goals

- No change to unlocking, the "done" column, or `started`.
- No new setting or toggle. Unit counting replaces step counting.

## Constraints and consequences

- **The header total is weighted too (accepted).** It sums cell fractions, so a counter
  with a large target weighs as much as that many checks.
- **Completion is unchanged.** Each value is capped at its max (`view.rs`
  already caps values that exceed a lowered target), so `done == total` holds exactly
  when every step is complete, the same as today.
- **Every counter has a target.** Validation rejects counters without one. A counter with
  target 0 adds 0/0.

## Approaches

1. **Sum capped values and maxima in `build_tracker_view` (chosen).** The fraction is
   computed in one place. `ObjectiveView` already carries the capped `value` and,
   for counters, the `target`.
2. **Compute it in the frontend.** Rejected: it would duplicate the logic in four
   components and split the definition of progress from the backend that owns it.
3. **Add a separate unit-based fraction next to the step-based one.** Rejected: it adds
   complexity nobody asked for, since only the unit view is wanted.

## Design

- In `src-tauri/src/view.rs`, where `done`/`total` are computed per cell, replace the
  step counts with sums: `done += o.value`, `total += o.target.unwrap_or(1)` (a check
  has `target: None` and max 1). Alternatively, add a small `objective_max` helper next
  to `is_complete` and use it in both.
- Keep the `done == total` check that records completed stages for unlocking.
- `overall_progress` needs no change: it already sums the cell fractions.

## Left to the builder

- Update the existing `view.rs` tests whose expected fractions change.
- Add a test for the example: a checked check plus a counter at 2/3 gives `3/4`.
- Add a test that a counter value above its target is capped, so the fraction doesn't
  exceed its total.
- Check frontend tests that hard-code fractions from backend fixtures (e.g.
  `StageDetailPanel.test.ts`). Fixtures built on the frontend side shouldn't need changes.
