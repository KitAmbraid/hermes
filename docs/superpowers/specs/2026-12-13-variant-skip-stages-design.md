# Per-variant skipped stages — Design

Date: 2026-12-13
Status: approved for implementation planning
Size: small change

## Intent

The user is writing an FFXIV job-leveling pack: variants are jobs, stages are
level brackets (`arr-1-30`, `arr-30-50`, …, each `requires` the previous one).
Some jobs start at level 1, others at 30–90. Today every job has every stage,
so a job that starts at 30 means clicking through checkboxes for brackets it
never plays. A variant needs to be able to say "this stage doesn't exist for
me".

## Goals

- A variant lists stages it skips. For that variant a skipped stage has no
  objectives to tick, contributes nothing to any total, and doesn't block
  stages that require it.
- Example: BRD skips nothing and must finish `arr-1-30` before `arr-30-50`
  unlocks. DRK skips `arr-1-30`; its `arr-1-30` cell is empty and its
  `arr-30-50` is unlocked from the start.

## Non-goals

- Changing a tracker's variant selection, or any other tracker editing.
- Per-objective or per-group skipping; skipping is whole stages only.

## Anti-goals

- A skipped stage must never read as "locked" or "unfinished" for that variant,
  and must never drag down the progress figures.
- Progress already saved must never be deleted because a pack update started
  skipping a stage.

## Approaches

- **Deny list on the variant (picked; the user proposed it).**
  `skip_stages: [arr-1-30]`. This is general: it can skip leading stages
  (late-starting jobs) and trailing ones (e.g. a job with a lower level cap,
  like Blue Mage).
- **Start stage on the variant** (`starts_at: arr-30-50`). This is shorter for
  the leveling case, but it can't express skipped trailing stages, so it was
  rejected.
- **Allow list on the stage** (`only: [BRD, …]`). This puts the data far from
  the job it describes, and for early brackets it means long lists. Rejected.

## Design

**Pack format.** `Variant` gains `skip_stages: Vec<String>` (default empty),
read out explicitly before the `#[serde(flatten)] attrs` bag. `skip_stages` is
therefore a reserved key that templates can't use.

**Validation** (`validate.rs`). Every id in `skip_stages` must name an existing
stage. Otherwise the pack gets a load problem at `variants[i].skip_stages[j]`
with a message like the existing one for an unknown `requires`. A duplicate id
in the list is also a problem.

**View** (`view.rs`, `build_tracker_view`).
- `VariantStageProgress` gains `skipped: bool`. For a skipped cell:
  `objectives` is empty, `progress` is `0/0`, and `locked` is false.
- A skipped stage counts as completed for that variant only once its own
  `requires` is met (or it has none). So the chain behaves as if the stage
  weren't there: skipping B in A → B → C makes C wait for A, while a job that
  skips `arr-1-30` and `arr-30-50` starts at `arr-50-60`. (Decided over
  turning `requires` into a list, which only prevents the jump if the pack
  author lists every earlier stage. A requires list can come later, as its own
  feature.)
- `StageView.locked` is true when every *non-skipped* variant is locked.
- A stage that every selected variant skips is left out of
  `TrackerView.stages` entirely (the row is hidden).
- `overall_progress` needs no change: skipped cells add `0/0`.

**Frontend.** A skipped cell renders empty (no fraction, no lock indicator)
and isn't clickable.

**set_objective.** Writing to a skipped (variant, stage) pair is rejected with
an error, like an out-of-range value.

**Pack updates** (`diff.rs`). A change to any variant's `skip_stages` counts as
a locking change, the same as a change to `requires` or `ordered`. Saved
progress for a newly skipped stage stays in the database, unused; it shows up
again if the skip is removed.

## Left to the builder

- The exact wording of the validation messages and hints, in the style of the
  existing messages.
- How the empty cell is styled, as long as it reads as "not applicable" and
  not as "locked".
- Tests: unit tests in `view.rs` for the BRD/DRK example, a chain of skipped
  stages, the row-locked rule, the hidden all-skipped row, and totals;
  validation tests for an unknown or duplicate id; a diff test; a grid
  component test for the skipped cell.
