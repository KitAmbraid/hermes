# Generic Pack-Driven Tracker Engine — Design

Date: 2026-12-10
Status: approved for implementation planning

## Context

Hermes is a desktop app (Tauri + SvelteKit) for tracking complex, multi-stage
video game processes. The first "pack" — `packs/ffxiv-zodiac.yaml` — describes
the FFXIV zodiac weapon questline: a pipeline of stages (Relic, Zenith, Atma,
Animus, Novus, Nexus, Braves, Zeta), each with objectives (checks, counters,
gauges), optional nested groups, item/currency costs, and inter-stage
dependencies (`requires`). Several stages carry per-job data (e.g. each job's
Relic stage references a different base weapon and beastman tribe quests via
templated strings like `{relic.beastmen[0]}`).

The goal is a **generic engine**: the pack format is expected to be refined as
more packs (for other games/processes) are added, so the frontend must not
hardcode anything specific to the zodiac pack's field names or shape.

## Confirmed requirements

- A tracker instance is created against one pack and a user-selected set of
  jobs (e.g. PLD + WAR + DRG for the zodiac pack's job axis).
- Every stage's progress is tracked **independently per job**, even for
  stages whose objective text is identical across jobs — this is what the
  pack's `slot_rule: one_job_per_stage` declares. There is no "shared, show
  once" cell; a stage × job pair always has its own progress state.
- UI layout: a grid with **stages as rows and jobs as columns**. Each cell
  shows that job's progress through that stage. Clicking a cell expands the
  stage's detail (objective checklist) for that job.
- Persistence is local SQLite, accessed from the Rust/Tauri backend.

## Architecture

**Approach: Rust owns pack parsing, slot computation, template resolution,
and persistence. The Tauri command surface is narrow and pack-agnostic — the
frontend never sees pack-specific fields, only generic resolved shapes.**
This was chosen over keeping engine logic in the frontend (TS) specifically
because the stated goal is genericity: adding a second pack for a different
game must require zero frontend changes, which only holds if the frontend
never interprets pack structure itself.

### 1. Pack schema (Rust-parsed)

```rust
struct Pack {
    id: String,
    version: u32,
    slot_rule: SlotRule,       // enum; only `OneJobPerStage` implemented today
    jobs: Vec<Job>,
    duties: HashMap<String, String>,
    items: Vec<Item>,
    stages: Vec<Stage>,
}

struct Job {
    id: String,
    attrs: serde_json::Value, // generic bag (e.g. the "relic" object) — not
                               // hardcoded to any one pack's attribute names
}

struct Stage {
    id: String,
    name: String,
    objectives: Vec<Objective>,
    groups: Vec<Group>,       // optional nested sub-stages (e.g. Animus books)
    costs: Vec<Cost>,
    requires: Option<String>, // id of stage that must complete first
    ordered: bool,
    default_order: Vec<String>,
}

struct Objective {
    id: String,
    kind: ObjectiveKind,      // Check | Counter { target } | Gauge { target }
    name_template: String,    // e.g. "{relic.beastmen[0]}"
    duty: Option<String>,
    costs: Vec<Cost>,
}
```

An unknown `slot_rule` value fails pack load with a clear error rather than
guessing at behavior — this is a deliberate stop-gap since the format is
expected to evolve; silently misinterpreting a new rule would corrupt
progress data.

### 2. Progress slots & resolved view-model

Per `OneJobPerStage`, Rust expands one progress slot per
`(job_id, stage_id, group_id?, objective_id)` for every job selected on the
tracker. Name templates are resolved server-side via a small dotted/indexed
path lookup into the job's `attrs` bag, so the frontend only ever receives
plain resolved strings — it has no template syntax to parse.

Resolved shapes sent over `invoke`:

```rust
struct TrackerView {
    id: String,
    pack_id: String,
    jobs: Vec<JobSummary>,       // { id, label }
    stages: Vec<StageView>,
}

struct StageView {
    id: String,
    label: String,
    locked: bool,                // true if its `requires` stage isn't complete
    per_job: Vec<JobStageProgress>,  // always one entry per selected job
}

struct JobStageProgress {
    job_id: String,
    progress: Fraction,          // completed / total, for the grid cell
    objectives: Vec<ObjectiveView>,
}

struct ObjectiveView {
    id: String,
    label: String,               // already template-resolved
    kind: ObjectiveKind,
    state: ObjectiveState,       // bool for Check, number for Counter/Gauge
    target: Option<u32>,
    costs: Vec<CostLine>,
    group_label: Option<String>, // flattened tag instead of a recursive tree
}
```

Groups are flattened into the objective list with a `group_label` tag rather
than exposed as a recursive structure — this keeps the frontend's rendering
logic to "map over a flat list," with no tree-walking.

### 3. SQLite schema

Pack *content* is never stored in the database — pack YAML files on disk
are the source of truth and are re-read/re-parsed on each relevant call
(they are small; caching is unnecessary complexity for v1). The database
only stores tracker state:

```sql
CREATE TABLE trackers (
  id TEXT PRIMARY KEY,
  pack_id TEXT NOT NULL,
  name TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE tracker_jobs (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  job_id TEXT NOT NULL,
  PRIMARY KEY (tracker_id, job_id)
);

CREATE TABLE objective_progress (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  job_id TEXT NOT NULL,
  stage_id TEXT NOT NULL,
  group_id TEXT,                 -- NULL when the objective isn't in a group
  objective_id TEXT NOT NULL,
  value INTEGER NOT NULL,        -- 0/1 for Check; count for Counter/Gauge
  PRIMARY KEY (tracker_id, job_id, stage_id, group_id, objective_id)
);
```

### 4. Tauri command surface

All commands are pack-agnostic — none take or return pack-specific field
names:

- `list_packs() -> Vec<PackSummary>`
- `get_pack_jobs(pack_id: String) -> Vec<JobOption>`
- `create_tracker(pack_id: String, name: String, job_ids: Vec<String>) -> String` (tracker id)
- `list_trackers() -> Vec<TrackerSummary>`
- `get_tracker_view(tracker_id: String) -> TrackerView`
- `set_objective(tracker_id, job_id, stage_id, group_id: Option<String>, objective_id, value) -> StageView`

`set_objective` validates against the pack's objective definition (Counter/Gauge
value must stay within `0..=target`; Check is 0/1) before persisting, and
returns the updated `StageView` so the frontend can patch its local state
without a full `get_tracker_view` round-trip.

### 5. Frontend

- Routes: `/` — tracker list + "New tracker" entry point; `/tracker/[id]` —
  the grid view.
- `TrackerGrid.svelte` — renders `StageView[]` as rows × `JobStageProgress`
  as columns; each cell shows a fraction and a filled/empty indicator.
  Clicking a cell opens `StageDetailPanel`.
- `StageDetailPanel.svelte` — shows the clicked job/stage's
  `ObjectiveView[]` as a checklist (checkbox for Check, stepper for
  Counter, numeric/slider input for Gauge), grouped visually by
  `group_label` where present, with cost lines listed. Calls `set_objective`
  on change and patches local state from the returned `StageView`.
- `NewTrackerDialog.svelte` — pack picker (one entry today) + job
  multi-select sourced from `get_pack_jobs`.
- `trackerStore` (Svelte 5 runes, `$state`) — thin wrapper around the
  `invoke` calls above; optimistic local update on `set_objective`,
  reconciled with the server's returned `StageView`.

### 6. Data flow

Pack YAML (bundled as a Tauri resource) → Rust parses on-demand for
`list_packs` / `get_pack_jobs` / `create_tracker` / `get_tracker_view` → SQLite
holds only progress + tracker metadata → `get_tracker_view` joins pack
structure with stored progress on every call → frontend renders the
resolved `TrackerView`.

### 7. Error handling

- A pack file that fails to parse, or declares an unsupported `slot_rule`,
  is skipped by `list_packs` with a log line — it does not appear in the
  picker, and does not crash the app.
- `set_objective` with an out-of-range value (negative, or past `target`)
  is rejected with an error the frontend surfaces inline on the cell; no
  partial write occurs.

### 8. Testing

- Rust unit tests using the real `ffxiv-zodiac.yaml` as a fixture: template
  resolution (`{relic.beastmen[0]}` → correct per-job string), slot
  expansion under `OneJobPerStage` (N jobs × M stage-objectives produces the
  expected slot count), and `set_objective` bounds validation.
- Frontend component test for `TrackerGrid` against a hand-built fixture
  `TrackerView` (correct fraction display, locked-stage rendering).
- Manual pass via the `run` workflow: create a tracker with 2+ jobs in the
  live Tauri app, toggle/increment objectives across stages and jobs, close
  and reopen the app, confirm all progress persisted correctly.

## Out of scope for this spec

- Multiple packs beyond `ffxiv-zodiac` (format will be revisited once a
  second pack exists).
- Any `slot_rule` other than `one_job_per_stage`.
- Cost/currency *inventory* tracking (the pack lists costs per
  stage/objective; this spec tracks objective completion, not whether the
  player has accumulated the listed materials).
