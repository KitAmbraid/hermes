# Groups as objectives, collapsible groups, group "Mark all done"

## Intent
Groups are a separate list in a stage (`stage.groups`), so the panel always shows
ungrouped steps first and groups after them. Pack authors can't interleave them, for
example "talk to NPC → Book I → Book II → hand in". Making a group a kind of objective
lets steps and groups sit in any order. While we're in there, groups become
collapsible (closed by default, open/closed remembered) and get their own
"Mark all done".

Hermes is pre-1.0, so a breaking pack-format change is fine. A format version
number comes at 1.0.0, not now.

## Goals
- A stage's `objectives:` list holds steps (`check`, `counter`) and groups
  (`type: group`) in any order. The panel shows them in that order.
- Groups are closed by default. Opening or closing one is remembered per
  tracker + variant + stage + group, and survives restarts.
- Each group header has a "Mark all done" button that completes only that group's
  steps.

## Non-goals
- Groups inside groups. One level only; validation rejects deeper nesting.
- A pack format version field.
- Converting old-format packs automatically.
- A group's own target, source or note. A group has id, name, costs and steps.

## Anti-goals
- Losing existing Zodiac progress. Group ids and step ids stay the same, and the
  progress key stays (stage, group id or "", step id).
- An old pack that fails without telling the author what to change.

## Approaches
- **Chosen: A — extend `Objective`.** `ObjectiveKind` gains `Group`. `Objective`
  gains `objectives: Vec<Objective>` (default empty). The validator enforces the
  shape rules with plain-language errors, as it does today. Code that walks steps
  descends into groups as it meets them.
- B — internally tagged enum (`Item::Check | Counter | Group`), with separate fields
  for each kind. Rejected: serde's `tag` + `deny_unknown_fields` is fragile, the
  errors come out generic, and it touches more code for little gain.
- Translating the new YAML into the old internal model at parse time. Rejected:
  the old model has no way to record step/group order, and keeping that order is
  the point of the change.

## Design

### Pack format
```yaml
objectives:
- id: talk_to_jalzahn
  type: check
  name: Talk to Jalzahn
- id: skyfall_i
  type: group
  name: Book of Skyfall I
  costs: [{currency: poetics, qty: 100}]
  objectives:
  - id: enemy_sea_wasp
    type: check
    name: 3 Sea Wasp
- id: hand_in
  type: check
  name: Hand in the books
```
- `Stage.groups` and the `Group` struct are removed. A stage with `groups:` fails
  to parse. The Packs page shows a hint in the style of the `slot_rule` one:
  "Move each group into objectives: with type: group."
- Validation (in `validate.rs`, plain-language messages):
  - a group needs at least one step;
  - a group can't have `target`, `source` or `note`;
  - a check or counter can't have `objectives`;
  - a group's steps can't be groups;
  - ids are unique within a stage's top-level list (steps and groups together) and
    within each group's list. (Today a step and a group could share an id. Now they
    can't. No shipped pack does this.)
- `packs/ffxiv-zodiac.yaml` is rewritten: Animus and Braves have only groups, so
  each `groups:` becomes `objectives:` and each group gains `type: group`. Every id
  stays the same.

### Backend
- Everything that walks steps (`view::flatten_objectives`, `build_materials`,
  `commands::find_objective`, `plan_completion`, `diff.rs` step flattening) walks
  `stage.objectives` in order and descends into groups. A group contributes its
  steps with `group_id = Some(group.id)`. Its costs go to materials as today.
- `ObjectiveView` stays a flat list of steps, in pack order, each carrying
  `groupId`/`groupLabel`. Groups themselves never get a progress row.
- **Group "Mark all done":** `complete_stage` takes an optional `group_id`. When
  set, `plan_completion` returns writes for that group's steps only. The same
  refusals apply (variant not in tracker, skipped, locked). An unknown group id is
  an error.
- **Open/closed state:** migration `0004_open_groups.sql`:
  ```sql
  CREATE TABLE open_groups (
    tracker_id TEXT NOT NULL REFERENCES trackers(id),
    variant_id TEXT NOT NULL,
    stage_id TEXT NOT NULL,
    group_id TEXT NOT NULL,
    PRIMARY KEY (tracker_id, variant_id, stage_id, group_id)
  );
  ```
  A row means the group is open, and no row means closed. That's why every group
  starts closed, including for existing trackers. The rows are deleted with the
  tracker: add `open_groups` to the table list in `db.rs`'s tracker delete, next
  to `stage_notes`.
  A new command `set_group_open(tracker_id, variant_id, stage_id, group_id, open)`
  inserts or deletes a row. Kanban trackers need no special case: they have the
  single hidden variant `_` (`pack::KANBAN_VARIANT`), which their cells, progress
  and the board's card click already use. Their rows use `variant_id = "_"`, which
  gives one open state per tracker + stage + group. Each `VariantStageProgress` cell gets
  `open_groups: Vec<String>`, which `load_view` fills like notes.

### Panel (`StageDetailPanel.svelte`)
- Sections are built from **consecutive runs** in the flat list: a run of
  ungrouped steps is one section, and each group is one section. A step that comes
  after a group shows after it.
- A group section is collapsible. Its header always shows a chevron, the name,
  `done / total` and "Mark all done". The steps and the group's materials show only
  when the group is open. Clicking the header (not the button) toggles it and calls
  `onGroupToggle(groupId, open)`. The page updates the state optimistically and
  sends `set_group_open`.
- Group "Mark all done" calls `onCompleteGroup(groupId)`. It's disabled when the
  group is complete or the panel is read-only (locked stage).
- Open/closed toggling also works on a read-only (locked) stage.

### Changelog
Add a breaking-change entry for the next minor version: the `groups:` key is gone,
groups are `type: group` objectives, and here's how to convert a pack by hand. List
collapsible groups and group "Mark all done" under Added.

## Calls I made (check these)
- The state is stored in SQLite (not localStorage), so it stays with the tracker
  and is deleted with it.
- Existing trackers start with every group closed. No migration opens them.
- Toggling is allowed on locked stages.
- The group header click toggles the group. The "Mark all done" button doesn't.
- The open state is part of the tracker view (per cell), so it needs no separate
  fetch.
- Step/group id collisions within a stage are now a validation error.

## Left to the builder
- Chevron styling and the open/close animation (if any), matching the current
  group look.
- The exact wording of the new validation messages, in the style of the existing
  ones.
- Test coverage: parsing/validation of each rule above, interleaved order in the
  view and panel, group-scoped completion and its refusals, open-state
  persistence and deletion (including a kanban tracker), and `diff.rs` with nested steps.
