# Pack Tracker Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the generic pack-driven tracker engine — a Rust/Tauri backend that parses pack YAML files, expands per-variant progress, persists state in SQLite, and exposes a pack-agnostic command surface; and a SvelteKit frontend that renders any pack's stages × variants as a grid and lets the user drive progress through it.

**Architecture:** Rust owns pack parsing, variant/template resolution, SQLite persistence, and view-model construction; it exposes six Tauri commands that never mention pack-specific field names. The Svelte frontend only renders the resolved `TrackerView`/`StageView`/`ObjectiveView` shapes it receives — it has no pack-parsing logic of its own.

**Tech Stack:** Tauri 2 + Rust (serde, serde_yaml, sqlx/sqlite, uuid), SvelteKit 2 + Svelte 5 (runes), vitest + @testing-library/svelte for frontend component tests, `cargo test` for backend tests.

**Spec:** docs/superpowers/specs/2026-12-10-pack-tracker-engine-design.md

## Global Constraints

- Pack content (YAML) is never stored in the database — only tracker metadata and progress values. (spec §3)
- Every stage's progress is tracked independently per variant, even when objective text is identical across variants — no merged/shared cells. (spec, Confirmed requirements)
- The Tauri command surface must stay pack-agnostic: no command name or parameter is specific to the zodiac pack's field names. (spec §4)
- An unknown `slot_rule` value must fail pack loading with a clear error, not be silently misinterpreted. (spec §1)
- `set_objective` must reject out-of-range values (negative, or past an objective's `target`) before any write occurs. (spec §7)
- UI layout: stages as rows, variants as columns, one independent cell per (stage, variant). (spec, Confirmed requirements)

---

### Task 1: Pack schema & YAML parsing

**Files:**
- Create: `src-tauri/src/pack.rs`
- Modify: `src-tauri/Cargo.toml` (add `serde_yaml`)
- Modify: `src-tauri/src/lib.rs:1` (add `mod pack;`)

**Interfaces:**
- Consumes: nothing (first task)
- Produces: `pack::Pack`, `pack::Variant`, `pack::Stage`, `pack::Group`, `pack::Objective`, `pack::ObjectiveKind` (`Check`/`Counter`/`Gauge`), `pack::Cost`, `pack::Item`, `pack::SlotRule` (`OneVariantPerStage`), `pack::load_pack_from_file(path: &std::path::Path) -> Result<Pack, String>`, `pack::list_pack_files(dir: &std::path::Path) -> Vec<std::path::PathBuf>`, `pack::packs_dir() -> std::path::PathBuf`

- [ ] **Step 1: Add `serde_yaml` dependency**

In `src-tauri/Cargo.toml`, under `[dependencies]`, add:

```toml
serde_yaml = "0.9"
```

- [ ] **Step 2: Write the failing test**

Create `src-tauri/src/pack.rs` with the test module only, referencing types that don't exist yet:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_zodiac_pack_fixture() {
        let path = packs_dir().join("ffxiv-zodiac.yaml");
        let pack = load_pack_from_file(&path).expect("pack should parse");

        assert_eq!(pack.pack, "ffxiv-zodiac");
        assert_eq!(pack.slot_rule, SlotRule::OneVariantPerStage);
        assert_eq!(pack.variants.len(), 10);
        assert_eq!(pack.stages[0].id, "relic");
        assert!(pack.stages[0].requires.is_none());

        let zenith = pack.stages.iter().find(|s| s.id == "zenith").unwrap();
        assert_eq!(zenith.requires.as_deref(), Some("relic"));
        assert!(zenith.objectives.is_empty());

        let animus = pack.stages.iter().find(|s| s.id == "animus").unwrap();
        assert_eq!(animus.groups.len(), 9);
    }

    #[test]
    fn unknown_slot_rule_fails_to_parse() {
        let yaml = "pack: bad\nversion: 1\nslot_rule: something_else\nvariants: []\nstages: []\n";
        assert!(serde_yaml::from_str::<Pack>(yaml).is_err());
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test pack:: -- --nocapture`
Expected: FAIL to compile — `Pack`, `load_pack_from_file`, `packs_dir`, `SlotRule` not defined.

- [ ] **Step 3: Write the implementation**

Add above the test module in `src-tauri/src/pack.rs`:

```rust
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Clone)]
pub struct Pack {
    pub pack: String,
    pub version: u32,
    pub slot_rule: SlotRule,
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub duties: HashMap<String, String>,
    #[serde(default)]
    pub items: Vec<Item>,
    pub stages: Vec<Stage>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlotRule {
    OneVariantPerStage,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Variant {
    pub id: String,
    #[serde(flatten)]
    pub attrs: HashMap<String, Value>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub source: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Stage {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub costs: Vec<Cost>,
    pub requires: Option<String>,
    #[serde(default)]
    pub ordered: bool,
    #[serde(default)]
    pub default_order: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub costs: Vec<Cost>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Objective {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: ObjectiveKind,
    pub name: String,
    pub target: Option<u32>,
    pub duty: Option<String>,
    #[serde(default)]
    pub costs: Vec<Cost>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectiveKind {
    Check,
    Counter,
    Gauge,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Cost {
    pub item: Option<String>,
    pub currency: Option<String>,
    pub qty: u32,
}

pub fn packs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("packs")
}

pub fn list_pack_files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    matches!(p.extension().and_then(|e| e.to_str()), Some("yaml") | Some("yml"))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_pack_from_file(path: &Path) -> Result<Pack, String> {
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_yaml::from_str(&content).map_err(|e| e.to_string())
}
```

- [ ] **Step 4: Register the module**

In `src-tauri/src/lib.rs`, add as the first line:

```rust
mod pack;
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cd src-tauri && cargo test pack:: -- --nocapture`
Expected: PASS (2 tests)

- [ ] **Step 6: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/pack.rs src-tauri/src/lib.rs
git commit -m "feat: parse pack YAML into typed schema"
```

---

### Task 2: Template resolution

**Files:**
- Modify: `src-tauri/src/pack.rs` (append to existing file)

**Interfaces:**
- Consumes: `pack::Variant.attrs: HashMap<String, Value>` (Task 1)
- Produces: `pack::resolve_template(template: &str, attrs: &HashMap<String, Value>) -> String`

- [ ] **Step 1: Write the failing test**

Add to the `tests` module in `src-tauri/src/pack.rs`:

```rust
    #[test]
    fn resolves_indexed_and_named_template_paths() {
        let mut attrs = HashMap::new();
        attrs.insert(
            "relic".to_string(),
            serde_json::json!({
                "base_weapon": "Aeolian Scimitar",
                "beastmen": ["Zahar'ak Lancer", "Zahar'ak Pugilist", "Zahar'ak Thaumaturge"]
            }),
        );

        assert_eq!(
            resolve_template("{relic.beastmen[0]}", &attrs),
            "Zahar'ak Lancer"
        );
        assert_eq!(
            resolve_template("Hand in {relic.base_weapon} with materia", &attrs),
            "Hand in Aeolian Scimitar with materia"
        );
        assert_eq!(resolve_template("Chimera trial", &attrs), "Chimera trial");
    }

    #[test]
    fn leaves_unresolvable_paths_untouched() {
        let attrs = HashMap::new();
        assert_eq!(resolve_template("{relic.beastmen[0]}", &attrs), "{relic.beastmen[0]}");
    }
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test pack:: -- --nocapture`
Expected: FAIL to compile — `resolve_template` not defined.

- [ ] **Step 3: Write the implementation**

Append to `src-tauri/src/pack.rs` (outside the test module):

```rust
pub fn resolve_template(template: &str, attrs: &HashMap<String, Value>) -> String {
    let mut result = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        result.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        match rest.find('}') {
            Some(end) => {
                let path = &rest[..end];
                match lookup_path(attrs, path) {
                    Some(resolved) => result.push_str(&resolved),
                    None => {
                        result.push('{');
                        result.push_str(path);
                        result.push('}');
                    }
                }
                rest = &rest[end + 1..];
            }
            None => {
                result.push('{');
                break;
            }
        }
    }
    result.push_str(rest);
    result
}

fn lookup_path(attrs: &HashMap<String, Value>, path: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    for segment in path.split('.') {
        match segment.find('[') {
            Some(bracket_pos) => {
                let (name, rest) = segment.split_at(bracket_pos);
                tokens.push(name.to_string());
                tokens.push(rest.trim_start_matches('[').trim_end_matches(']').to_string());
            }
            None => tokens.push(segment.to_string()),
        }
    }

    let mut current: Option<&Value> = None;
    for (i, token) in tokens.iter().enumerate() {
        current = if i == 0 {
            attrs.get(token.as_str())
        } else if let Ok(idx) = token.parse::<usize>() {
            current.and_then(|v| v.as_array()).and_then(|a| a.get(idx))
        } else {
            current.and_then(|v| v.as_object()).and_then(|o| o.get(token))
        };
        current?;
    }

    current.map(|v| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cd src-tauri && cargo test pack:: -- --nocapture`
Expected: PASS (4 tests)

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/pack.rs
git commit -m "feat: resolve {path} templates against a variant's attribute bag"
```

---

### Task 3: SQLite persistence

**Files:**
- Create: `src-tauri/migrations/0001_init.sql`
- Create: `src-tauri/src/db.rs`
- Modify: `src-tauri/Cargo.toml` (add `sqlx`, `uuid`)
- Modify: `src-tauri/src/lib.rs` (add `mod db;`)

**Interfaces:**
- Consumes: nothing pack-related; standalone persistence layer
- Produces: `db::init_pool(db_path: &str) -> Result<sqlx::SqlitePool, sqlx::Error>`, `db::TrackerRow { id, pack_id, name, created_at }`, `db::create_tracker(pool, pack_id: &str, name: &str, variant_ids: &[String]) -> Result<String, sqlx::Error>`, `db::list_trackers(pool) -> Result<Vec<TrackerRow>, sqlx::Error>`, `db::get_tracker(pool, tracker_id: &str) -> Result<Option<TrackerRow>, sqlx::Error>`, `db::get_tracker_variant_ids(pool, tracker_id: &str) -> Result<Vec<String>, sqlx::Error>`, `db::get_progress_map(pool, tracker_id: &str) -> Result<HashMap<(String,String,String,String), i64>, sqlx::Error>` (key = variant_id, stage_id, group_id ("" if none), objective_id), `db::set_progress(pool, tracker_id, variant_id, stage_id, group_id: &str, objective_id, value: i64) -> Result<(), sqlx::Error>`

- [ ] **Step 1: Add dependencies**

In `src-tauri/Cargo.toml`, under `[dependencies]`, add:

```toml
sqlx = { version = "0.8", default-features = false, features = ["runtime-tokio", "sqlite", "macros"] }
uuid = { version = "1", features = ["v4"] }
```

Under a new `[dev-dependencies]` section (create it if absent):

```toml
[dev-dependencies]
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

- [ ] **Step 2: Write the migration**

Create `src-tauri/migrations/0001_init.sql`:

```sql
CREATE TABLE trackers (
  id TEXT PRIMARY KEY,
  pack_id TEXT NOT NULL,
  name TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE tracker_variants (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  variant_id TEXT NOT NULL,
  PRIMARY KEY (tracker_id, variant_id)
);

CREATE TABLE objective_progress (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  variant_id TEXT NOT NULL,
  stage_id TEXT NOT NULL,
  group_id TEXT NOT NULL DEFAULT '',
  objective_id TEXT NOT NULL,
  value INTEGER NOT NULL,
  PRIMARY KEY (tracker_id, variant_id, stage_id, group_id, objective_id)
);
```

`group_id` uses `''` rather than `NULL` for "no group" deliberately: SQLite treats `NULL` as distinct from itself in uniqueness checks, so a nullable `group_id` would let duplicate rows slip past the primary key for every ungrouped objective.

- [ ] **Step 3: Write the failing test**

Create `src-tauri/src/db.rs`:

```rust
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::Row;
use std::collections::HashMap;

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn creates_and_lists_trackers() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "ffxiv-zodiac", "My Relics", &["PLD".into(), "WAR".into()])
            .await
            .unwrap();

        let trackers = list_trackers(&pool).await.unwrap();
        assert_eq!(trackers.len(), 1);
        assert_eq!(trackers[0].id, id);
        assert_eq!(trackers[0].pack_id, "ffxiv-zodiac");

        let variant_ids = get_tracker_variant_ids(&pool, &id).await.unwrap();
        assert_eq!(variant_ids, vec!["PLD".to_string(), "WAR".to_string()]);
    }

    #[tokio::test]
    async fn round_trips_progress_values() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "ffxiv-zodiac", "My Relics", &["PLD".into()])
            .await
            .unwrap();

        set_progress(&pool, &id, "PLD", "relic", "", "broken_weapon", 1)
            .await
            .unwrap();
        set_progress(&pool, &id, "PLD", "relic", "", "broken_weapon", 1)
            .await
            .unwrap(); // upsert, not a duplicate row

        let progress = get_progress_map(&pool, &id).await.unwrap();
        assert_eq!(
            progress.get(&("PLD".to_string(), "relic".to_string(), "".to_string(), "broken_weapon".to_string())),
            Some(&1)
        );
        assert_eq!(progress.len(), 1);
    }
}
```

- [ ] **Step 4: Run test to verify it fails**

Run: `cd src-tauri && cargo test db:: -- --nocapture`
Expected: FAIL to compile — `create_tracker`, `list_trackers`, etc. not defined.

- [ ] **Step 5: Write the implementation**

Insert above the `#[cfg(test)]` block in `src-tauri/src/db.rs`:

```rust
pub struct TrackerRow {
    pub id: String,
    pub pack_id: String,
    pub name: String,
    pub created_at: String,
}

fn row_to_tracker(row: SqliteRow) -> Result<TrackerRow, sqlx::Error> {
    Ok(TrackerRow {
        id: row.try_get("id")?,
        pack_id: row.try_get("pack_id")?,
        name: row.try_get("name")?,
        created_at: row.try_get("created_at")?,
    })
}

pub async fn init_pool(db_path: &str) -> Result<SqlitePool, sqlx::Error> {
    let pool = SqlitePoolOptions::new()
        .connect(&format!("sqlite://{}?mode=rwc", db_path))
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub async fn create_tracker(
    pool: &SqlitePool,
    pack_id: &str,
    name: &str,
    variant_ids: &[String],
) -> Result<String, sqlx::Error> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO trackers (id, pack_id, name) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(pack_id)
        .bind(name)
        .execute(pool)
        .await?;

    for variant_id in variant_ids {
        sqlx::query("INSERT INTO tracker_variants (tracker_id, variant_id) VALUES (?, ?)")
            .bind(&id)
            .bind(variant_id)
            .execute(pool)
            .await?;
    }

    Ok(id)
}

pub async fn list_trackers(pool: &SqlitePool) -> Result<Vec<TrackerRow>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, pack_id, name, created_at FROM trackers ORDER BY created_at DESC")
        .fetch_all(pool)
        .await?;
    rows.into_iter().map(row_to_tracker).collect()
}

pub async fn get_tracker(pool: &SqlitePool, tracker_id: &str) -> Result<Option<TrackerRow>, sqlx::Error> {
    let row = sqlx::query("SELECT id, pack_id, name, created_at FROM trackers WHERE id = ?")
        .bind(tracker_id)
        .fetch_optional(pool)
        .await?;
    row.map(row_to_tracker).transpose()
}

pub async fn get_tracker_variant_ids(pool: &SqlitePool, tracker_id: &str) -> Result<Vec<String>, sqlx::Error> {
    let rows = sqlx::query("SELECT variant_id FROM tracker_variants WHERE tracker_id = ? ORDER BY variant_id")
        .bind(tracker_id)
        .fetch_all(pool)
        .await?;
    rows.into_iter().map(|r| r.try_get("variant_id")).collect()
}

pub async fn get_progress_map(
    pool: &SqlitePool,
    tracker_id: &str,
) -> Result<HashMap<(String, String, String, String), i64>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT variant_id, stage_id, group_id, objective_id, value FROM objective_progress WHERE tracker_id = ?",
    )
    .bind(tracker_id)
    .fetch_all(pool)
    .await?;

    let mut map = HashMap::new();
    for row in rows {
        let key = (
            row.try_get::<String, _>("variant_id")?,
            row.try_get::<String, _>("stage_id")?,
            row.try_get::<String, _>("group_id")?,
            row.try_get::<String, _>("objective_id")?,
        );
        map.insert(key, row.try_get::<i64, _>("value")?);
    }
    Ok(map)
}

pub async fn set_progress(
    pool: &SqlitePool,
    tracker_id: &str,
    variant_id: &str,
    stage_id: &str,
    group_id: &str,
    objective_id: &str,
    value: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO objective_progress (tracker_id, variant_id, stage_id, group_id, objective_id, value)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (tracker_id, variant_id, stage_id, group_id, objective_id)
         DO UPDATE SET value = excluded.value",
    )
    .bind(tracker_id)
    .bind(variant_id)
    .bind(stage_id)
    .bind(group_id)
    .bind(objective_id)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}
```

- [ ] **Step 6: Register the module**

In `src-tauri/src/lib.rs`, add `mod db;` below `mod pack;`.

- [ ] **Step 7: Run test to verify it passes**

Run: `cd src-tauri && cargo test db:: -- --nocapture`
Expected: PASS (2 tests)

- [ ] **Step 8: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/migrations/0001_init.sql src-tauri/src/db.rs src-tauri/src/lib.rs
git commit -m "feat: add SQLite persistence for trackers and objective progress"
```

---

### Task 4: Resolved view-model

**Files:**
- Create: `src-tauri/src/view.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod view;`)

**Interfaces:**
- Consumes: `pack::{Pack, Variant, Stage, Objective, ObjectiveKind, resolve_template}` (Tasks 1-2); progress map shape `HashMap<(String,String,String,String), i64>` keyed `(variant_id, stage_id, group_id, objective_id)` (Task 3)
- Produces: `view::{Fraction, CostLine, ObjectiveView, VariantStageProgress, StageView, VariantSummary, TrackerView}`, `view::build_tracker_view(tracker_id: &str, pack: &Pack, variant_ids: &[String], progress: &HashMap<(String,String,String,String), i64>) -> TrackerView`

- [ ] **Step 1: Write the failing test**

Create `src-tauri/src/view.rs` with the test module, building a small synthetic pack inline (not the full zodiac fixture, so the test is self-contained):

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{Cost, Objective, ObjectiveKind, Pack, SlotRule, Stage, Variant};
    use std::collections::HashMap;

    fn two_stage_pack() -> Pack {
        Pack {
            pack: "test-pack".into(),
            version: 1,
            slot_rule: SlotRule::OneVariantPerStage,
            variants: vec![
                Variant { id: "PLD".into(), attrs: HashMap::new() },
                Variant { id: "WAR".into(), attrs: HashMap::new() },
            ],
            duties: HashMap::new(),
            items: vec![],
            stages: vec![
                Stage {
                    id: "stage_a".into(),
                    name: "Stage A".into(),
                    objectives: vec![Objective {
                        id: "obj_a".into(),
                        kind: ObjectiveKind::Check,
                        name: "Do the thing".into(),
                        target: None,
                        duty: None,
                        costs: vec![],
                    }],
                    groups: vec![],
                    costs: vec![],
                    requires: None,
                    ordered: false,
                    default_order: vec![],
                },
                Stage {
                    id: "stage_b".into(),
                    name: "Stage B".into(),
                    objectives: vec![Objective {
                        id: "obj_b".into(),
                        kind: ObjectiveKind::Counter,
                        name: "Count to 2".into(),
                        target: Some(2),
                        duty: None,
                        costs: vec![Cost { item: Some("widget".into()), currency: None, qty: 3 }],
                    }],
                    groups: vec![],
                    costs: vec![],
                    requires: Some("stage_a".into()),
                    ordered: false,
                    default_order: vec![],
                },
            ],
        }
    }

    #[test]
    fn second_stage_is_locked_until_the_first_is_complete_for_every_variant() {
        let pack = two_stage_pack();
        let variant_ids = vec!["PLD".to_string(), "WAR".to_string()];
        let empty = HashMap::new();

        let view = build_tracker_view("t1", &pack, &variant_ids, &empty);
        assert!(!view.stages[0].locked);
        assert!(view.stages[1].locked);

        let mut progress = HashMap::new();
        progress.insert(("PLD".to_string(), "stage_a".to_string(), "".to_string(), "obj_a".to_string()), 1);
        progress.insert(("WAR".to_string(), "stage_a".to_string(), "".to_string(), "obj_a".to_string()), 1);

        let view = build_tracker_view("t1", &pack, &variant_ids, &progress);
        assert!(!view.stages[1].locked);
    }

    #[test]
    fn each_variant_gets_independent_progress_and_cost_lines() {
        let pack = two_stage_pack();
        let variant_ids = vec!["PLD".to_string(), "WAR".to_string()];
        let mut progress = HashMap::new();
        progress.insert(("PLD".to_string(), "stage_b".to_string(), "".to_string(), "obj_b".to_string()), 1);

        let view = build_tracker_view("t1", &pack, &variant_ids, &progress);
        let stage_b = &view.stages[1];

        let pld = stage_b.per_variant.iter().find(|p| p.variant_id == "PLD").unwrap();
        assert_eq!(pld.progress.done, 0); // 1 < target 2, not yet complete
        assert_eq!(pld.objectives[0].value, 1);
        assert_eq!(pld.objectives[0].costs[0].qty, 3);

        let war = stage_b.per_variant.iter().find(|p| p.variant_id == "WAR").unwrap();
        assert_eq!(war.objectives[0].value, 0);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd src-tauri && cargo test view:: -- --nocapture`
Expected: FAIL to compile — `build_tracker_view` and view types not defined.

- [ ] **Step 3: Write the implementation**

Insert above the `#[cfg(test)]` block in `src-tauri/src/view.rs`:

```rust
use crate::pack::{resolve_template, Objective, ObjectiveKind, Pack, Stage, Variant};
use serde::Serialize;
use std::collections::HashMap;

type ProgressMap = HashMap<(String, String, String, String), i64>;

#[derive(Debug, Serialize, Clone)]
pub struct Fraction {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CostLine {
    pub label: String,
    pub qty: u32,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveView {
    pub id: String,
    pub label: String,
    pub kind: ObjectiveKind,
    pub value: u32,
    pub target: Option<u32>,
    pub costs: Vec<CostLine>,
    pub group_id: Option<String>,
    pub group_label: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VariantStageProgress {
    pub variant_id: String,
    pub progress: Fraction,
    pub objectives: Vec<ObjectiveView>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StageView {
    pub id: String,
    pub label: String,
    pub locked: bool,
    pub per_variant: Vec<VariantStageProgress>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VariantSummary {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrackerView {
    pub id: String,
    pub pack_id: String,
    pub variants: Vec<VariantSummary>,
    pub stages: Vec<StageView>,
}

fn is_complete(objective: &ObjectiveView) -> bool {
    match objective.target {
        Some(target) => objective.value >= target,
        None => objective.value >= 1,
    }
}

fn build_objective_view(
    objective: &Objective,
    variant: &Variant,
    variant_id: &str,
    stage_id: &str,
    group_id: Option<&str>,
    group_label: Option<&str>,
    progress: &ProgressMap,
) -> ObjectiveView {
    let label = resolve_template(&objective.name, &variant.attrs);
    let key = (
        variant_id.to_string(),
        stage_id.to_string(),
        group_id.unwrap_or("").to_string(),
        objective.id.clone(),
    );
    let value = progress.get(&key).copied().unwrap_or(0) as u32;
    let target = match objective.kind {
        ObjectiveKind::Check => None,
        ObjectiveKind::Counter | ObjectiveKind::Gauge => objective.target,
    };

    ObjectiveView {
        id: objective.id.clone(),
        label,
        kind: objective.kind,
        value,
        target,
        costs: objective
            .costs
            .iter()
            .map(|c| CostLine {
                label: c.item.clone().or_else(|| c.currency.clone()).unwrap_or_default(),
                qty: c.qty,
            })
            .collect(),
        group_id: group_id.map(|g| g.to_string()),
        group_label: group_label.map(|g| g.to_string()),
    }
}

fn flatten_objectives(stage: &Stage, variant: &Variant, variant_id: &str, progress: &ProgressMap) -> Vec<ObjectiveView> {
    let mut out: Vec<ObjectiveView> = stage
        .objectives
        .iter()
        .map(|o| build_objective_view(o, variant, variant_id, &stage.id, None, None, progress))
        .collect();

    for group in &stage.groups {
        out.extend(group.objectives.iter().map(|o| {
            build_objective_view(
                o,
                variant,
                variant_id,
                &stage.id,
                Some(&group.id),
                Some(&group.name),
                progress,
            )
        }));
    }

    out
}

// Stage order in a pack is assumed to be dependency order (a stage's
// `requires` always names an earlier stage), so a single forward pass
// can track which stages are already complete.
pub fn build_tracker_view(tracker_id: &str, pack: &Pack, variant_ids: &[String], progress: &ProgressMap) -> TrackerView {
    let variant_by_id: HashMap<&str, &Variant> = pack.variants.iter().map(|v| (v.id.as_str(), v)).collect();

    let variants = variant_ids
        .iter()
        .filter_map(|id| variant_by_id.get(id.as_str()).map(|v| VariantSummary { id: v.id.clone(), label: v.id.clone() }))
        .collect();

    let mut completed_stage_ids: Vec<&str> = Vec::new();

    let stages = pack
        .stages
        .iter()
        .map(|stage| {
            let locked = stage
                .requires
                .as_deref()
                .map(|req| !completed_stage_ids.contains(&req))
                .unwrap_or(false);

            let per_variant: Vec<VariantStageProgress> = variant_ids
                .iter()
                .filter_map(|variant_id| {
                    let variant = variant_by_id.get(variant_id.as_str())?;
                    let objectives = flatten_objectives(stage, variant, variant_id, progress);
                    let done = objectives.iter().filter(|o| is_complete(o)).count() as u32;
                    let total = objectives.len() as u32;
                    Some(VariantStageProgress {
                        variant_id: variant_id.clone(),
                        progress: Fraction { done, total },
                        objectives,
                    })
                })
                .collect();

            let fully_done = !per_variant.is_empty() && per_variant.iter().all(|p| p.progress.done == p.progress.total);
            if fully_done {
                completed_stage_ids.push(stage.id.as_str());
            }

            StageView { id: stage.id.clone(), label: stage.name.clone(), locked, per_variant }
        })
        .collect();

    TrackerView { id: tracker_id.to_string(), pack_id: pack.pack.clone(), variants, stages }
}
```

- [ ] **Step 4: Register the module**

In `src-tauri/src/lib.rs`, add `mod view;` below `mod db;`.

- [ ] **Step 5: Run test to verify it passes**

Run: `cd src-tauri && cargo test view:: -- --nocapture`
Expected: PASS (2 tests)

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/view.rs src-tauri/src/lib.rs
git commit -m "feat: build resolved per-variant tracker view-model"
```

---

### Task 5: Tauri commands & app wiring

**Files:**
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs` (replace entire file contents)

**Interfaces:**
- Consumes: `pack::{Pack, Stage, Objective, ObjectiveKind, load_pack_from_file, list_pack_files, packs_dir}` (Task 1), `db::*` (Task 3), `view::{TrackerView, StageView, build_tracker_view}` (Task 4)
- Produces: Tauri commands `list_packs`, `get_pack_variants`, `create_tracker`, `list_trackers`, `get_tracker_view`, `set_objective`; `AppState { pool: sqlx::SqlitePool }`

- [ ] **Step 1: Write `commands.rs`**

Create `src-tauri/src/commands.rs`:

```rust
use crate::pack::{self, ObjectiveKind};
use crate::view::{self, StageView, TrackerView};
use crate::{db, AppState};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSummary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackerSummary {
    pub id: String,
    pub pack_id: String,
    pub name: String,
    pub created_at: String,
}

fn load_pack_by_id(pack_id: &str) -> Result<pack::Pack, String> {
    pack::list_pack_files(&pack::packs_dir())
        .into_iter()
        .find_map(|path| {
            let loaded = pack::load_pack_from_file(&path).ok()?;
            (loaded.pack == pack_id).then_some(loaded)
        })
        .ok_or_else(|| format!("pack not found: {pack_id}"))
}

fn find_objective<'a>(
    stage: &'a pack::Stage,
    group_id: Option<&str>,
    objective_id: &str,
) -> Option<&'a pack::Objective> {
    match group_id {
        None => stage.objectives.iter().find(|o| o.id == objective_id),
        Some(group_id) => stage
            .groups
            .iter()
            .find(|g| g.id == group_id)?
            .objectives
            .iter()
            .find(|o| o.id == objective_id),
    }
}

#[tauri::command]
pub fn list_packs() -> Vec<PackSummary> {
    pack::list_pack_files(&pack::packs_dir())
        .into_iter()
        .filter_map(|path| match pack::load_pack_from_file(&path) {
            Ok(p) => Some(PackSummary { id: p.pack.clone(), name: p.pack }),
            Err(e) => {
                eprintln!("skipping pack {path:?}: {e}");
                None
            }
        })
        .collect()
}

#[tauri::command]
pub fn get_pack_variants(pack_id: String) -> Result<Vec<VariantOption>, String> {
    let pack = load_pack_by_id(&pack_id)?;
    Ok(pack
        .variants
        .into_iter()
        .map(|v| VariantOption { id: v.id.clone(), label: v.id })
        .collect())
}

#[tauri::command]
pub async fn create_tracker(
    state: State<'_, AppState>,
    pack_id: String,
    name: String,
    variant_ids: Vec<String>,
) -> Result<String, String> {
    load_pack_by_id(&pack_id)?;
    db::create_tracker(&state.pool, &pack_id, &name, &variant_ids)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_trackers(state: State<'_, AppState>) -> Result<Vec<TrackerSummary>, String> {
    let rows = db::list_trackers(&state.pool).await.map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|r| TrackerSummary { id: r.id, pack_id: r.pack_id, name: r.name, created_at: r.created_at })
        .collect())
}

#[tauri::command]
pub async fn get_tracker_view(state: State<'_, AppState>, tracker_id: String) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = load_pack_by_id(&tracker.pack_id)?;
    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id).await.map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id).await.map_err(|e| e.to_string())?;
    Ok(view::build_tracker_view(&tracker_id, &pack, &variant_ids, &progress))
}

#[tauri::command]
pub async fn set_objective(
    state: State<'_, AppState>,
    tracker_id: String,
    variant_id: String,
    stage_id: String,
    group_id: Option<String>,
    objective_id: String,
    value: u32,
) -> Result<StageView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = load_pack_by_id(&tracker.pack_id)?;
    let stage = pack.stages.iter().find(|s| s.id == stage_id).ok_or_else(|| "stage not found".to_string())?;
    let objective = find_objective(stage, group_id.as_deref(), &objective_id).ok_or_else(|| "objective not found".to_string())?;

    let max = match objective.kind {
        ObjectiveKind::Check => 1,
        ObjectiveKind::Counter | ObjectiveKind::Gauge => objective.target.unwrap_or(0),
    };
    if value > max {
        return Err(format!("value {value} exceeds target {max}"));
    }

    db::set_progress(
        &state.pool,
        &tracker_id,
        &variant_id,
        &stage_id,
        group_id.as_deref().unwrap_or(""),
        &objective_id,
        value as i64,
    )
    .await
    .map_err(|e| e.to_string())?;

    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id).await.map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id).await.map_err(|e| e.to_string())?;
    let updated = view::build_tracker_view(&tracker_id, &pack, &variant_ids, &progress);
    updated.stages.into_iter().find(|s| s.id == stage_id).ok_or_else(|| "stage missing from view".to_string())
}
```

- [ ] **Step 2: Rewrite `lib.rs`**

Replace the full contents of `src-tauri/src/lib.rs` with:

```rust
mod commands;
mod db;
mod pack;
mod view;

use tauri::Manager;

pub struct AppState {
    pub pool: sqlx::SqlitePool,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::block_on(async move {
                let data_dir = handle.path().app_data_dir().expect("no app data dir");
                std::fs::create_dir_all(&data_dir).expect("create app data dir");
                let db_path = data_dir.join("hermes.db");
                let pool = db::init_pool(db_path.to_str().expect("non-utf8 db path"))
                    .await
                    .expect("db init failed");
                handle.manage(AppState { pool });
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_packs,
            commands::get_pack_variants,
            commands::create_tracker,
            commands::list_trackers,
            commands::get_tracker_view,
            commands::set_objective,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

This drops the template's `greet` command, which nothing in the app uses anymore.

- [ ] **Step 3: Verify the whole backend builds**

Run: `cd src-tauri && cargo build`
Expected: builds with no errors (warnings about unused `Objective`/`Cost` fields are fine).

- [ ] **Step 4: Verify all backend tests still pass**

Run: `cd src-tauri && cargo test`
Expected: PASS (8 tests total across `pack`, `db`, `view`)

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: expose pack-agnostic Tauri commands for the tracker engine"
```

---

### Task 6: Frontend types & API wrapper

**Files:**
- Create: `src/lib/types.ts`
- Create: `src/lib/api.ts`

**Interfaces:**
- Consumes: the JSON shapes produced by the Task 5 commands (camelCase, matching Rust's `#[serde(rename_all = "camelCase")]`)
- Produces: TS types `PackSummary`, `VariantOption`, `TrackerSummary`, `Fraction`, `CostLine`, `ObjectiveKind`, `ObjectiveView`, `VariantStageProgress`, `StageView`, `VariantSummary`, `TrackerView`; functions `listPacks`, `getPackVariants`, `createTracker`, `listTrackers`, `getTrackerView`, `setObjective`

- [ ] **Step 1: Write `types.ts`**

Create `src/lib/types.ts`:

```ts
export type ObjectiveKind = "check" | "counter" | "gauge";

export interface CostLine {
  label: string;
  qty: number;
}

export interface ObjectiveView {
  id: string;
  label: string;
  kind: ObjectiveKind;
  value: number;
  target: number | null;
  costs: CostLine[];
  groupId: string | null;
  groupLabel: string | null;
}

export interface Fraction {
  done: number;
  total: number;
}

export interface VariantStageProgress {
  variantId: string;
  progress: Fraction;
  objectives: ObjectiveView[];
}

export interface StageView {
  id: string;
  label: string;
  locked: boolean;
  perVariant: VariantStageProgress[];
}

export interface VariantSummary {
  id: string;
  label: string;
}

export interface TrackerView {
  id: string;
  packId: string;
  variants: VariantSummary[];
  stages: StageView[];
}

export interface PackSummary {
  id: string;
  name: string;
}

export interface VariantOption {
  id: string;
  label: string;
}

export interface TrackerSummary {
  id: string;
  packId: string;
  name: string;
  createdAt: string;
}
```

- [ ] **Step 2: Write `api.ts`**

Create `src/lib/api.ts`:

```ts
import { invoke } from "@tauri-apps/api/core";
import type {
  PackSummary,
  VariantOption,
  TrackerSummary,
  TrackerView,
  StageView,
} from "./types";

export function listPacks(): Promise<PackSummary[]> {
  return invoke("list_packs");
}

export function getPackVariants(packId: string): Promise<VariantOption[]> {
  return invoke("get_pack_variants", { packId });
}

export function createTracker(
  packId: string,
  name: string,
  variantIds: string[],
): Promise<string> {
  return invoke("create_tracker", { packId, name, variantIds });
}

export function listTrackers(): Promise<TrackerSummary[]> {
  return invoke("list_trackers");
}

export function getTrackerView(trackerId: string): Promise<TrackerView> {
  return invoke("get_tracker_view", { trackerId });
}

export function setObjective(
  trackerId: string,
  variantId: string,
  stageId: string,
  groupId: string | null,
  objectiveId: string,
  value: number,
): Promise<StageView> {
  return invoke("set_objective", {
    trackerId,
    variantId,
    stageId,
    groupId,
    objectiveId,
    value,
  });
}
```

- [ ] **Step 3: Type-check the frontend**

Run: `bun run check`
Expected: no errors referencing `src/lib/types.ts` or `src/lib/api.ts`

- [ ] **Step 4: Commit**

```bash
git add src/lib/types.ts src/lib/api.ts
git commit -m "feat: add frontend types and Tauri command wrappers"
```

---

### Task 7: Vitest setup & `TrackerGrid`

**Files:**
- Modify: `package.json` (add vitest devDependencies and `test` script)
- Modify: `vite.config.js` (add `test` config)
- Create: `src/lib/components/TrackerGrid.svelte`
- Create: `src/lib/components/TrackerGrid.test.ts`

**Interfaces:**
- Consumes: `TrackerView` (Task 6)
- Produces: `TrackerGrid.svelte` with props `{ view: TrackerView; onCellClick: (stageId: string, variantId: string) => void }`

- [ ] **Step 1: Add test tooling**

In `package.json`, add to `"scripts"`:

```json
"test": "vitest run"
```

Add to `"devDependencies"`:

```json
"vitest": "^3.0.0",
"@testing-library/svelte": "^5.2.0",
"jsdom": "^25.0.0"
```

Run: `bun install`

- [ ] **Step 2: Wire vitest into the Vite config**

In `vite.config.js`, change the `defineConfig` call to include a `test` block:

```js
export default defineConfig(() => ({
  plugins: [sveltekit()],
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
```

- [ ] **Step 3: Write the failing test**

Create `src/lib/components/TrackerGrid.test.ts`:

```ts
import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/svelte";
import TrackerGrid from "./TrackerGrid.svelte";
import type { TrackerView } from "../types";

const view: TrackerView = {
  id: "t1",
  packId: "ffxiv-zodiac",
  variants: [
    { id: "PLD", label: "PLD" },
    { id: "WAR", label: "WAR" },
  ],
  stages: [
    {
      id: "relic",
      label: "Relic",
      locked: false,
      perVariant: [
        { variantId: "PLD", progress: { done: 5, total: 12 }, objectives: [] },
        { variantId: "WAR", progress: { done: 3, total: 12 }, objectives: [] },
      ],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        { variantId: "PLD", progress: { done: 0, total: 3 }, objectives: [] },
        { variantId: "WAR", progress: { done: 0, total: 3 }, objectives: [] },
      ],
    },
  ],
};

describe("TrackerGrid", () => {
  test("renders a row per stage and a progress cell per variant", () => {
    render(TrackerGrid, { props: { view, onCellClick: vi.fn() } });

    expect(screen.getByText("PLD")).toBeInTheDocument();
    expect(screen.getByText("WAR")).toBeInTheDocument();
    expect(screen.getByText("Relic")).toBeInTheDocument();
    expect(screen.getByText("5/12")).toBeInTheDocument();
    expect(screen.getByText("3/12")).toBeInTheDocument();
  });

  test("disables cells in a locked stage", () => {
    render(TrackerGrid, { props: { view, onCellClick: vi.fn() } });

    const lockedCell = screen.getByText("0/3", { selector: "button" });
    expect(lockedCell).toBeDisabled();
  });
});
```

- [ ] **Step 4: Run test to verify it fails**

Run: `bun run test`
Expected: FAIL — `TrackerGrid.svelte` does not exist.

- [ ] **Step 5: Write the implementation**

Create `src/lib/components/TrackerGrid.svelte`:

```svelte
<script lang="ts">
  import type { TrackerView } from "../types";

  let {
    view,
    onCellClick,
  }: {
    view: TrackerView;
    onCellClick: (stageId: string, variantId: string) => void;
  } = $props();
</script>

<table class="tracker-grid">
  <thead>
    <tr>
      <th></th>
      {#each view.variants as variant (variant.id)}
        <th>{variant.label}</th>
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each view.stages as stage (stage.id)}
      <tr class:locked={stage.locked}>
        <th>{stage.label}</th>
        {#each stage.perVariant as cell (cell.variantId)}
          <td>
            <button
              type="button"
              disabled={stage.locked}
              onclick={() => onCellClick(stage.id, cell.variantId)}
            >
              {cell.progress.done}/{cell.progress.total}
            </button>
          </td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .tracker-grid {
    border-collapse: collapse;
    width: 100%;
  }
  .tracker-grid th,
  .tracker-grid td {
    border: 1px solid #ccc;
    padding: 0.5rem;
    text-align: center;
  }
  tr.locked {
    opacity: 0.5;
  }
</style>
```

- [ ] **Step 6: Run test to verify it passes**

Run: `bun run test`
Expected: PASS (2 tests)

- [ ] **Step 7: Commit**

```bash
git add package.json bun.lock vite.config.js src/lib/components/TrackerGrid.svelte src/lib/components/TrackerGrid.test.ts
git commit -m "feat: add TrackerGrid component rendering stages x variants"
```

---

### Task 8: `StageDetailPanel`

**Files:**
- Create: `src/lib/components/StageDetailPanel.svelte`

**Interfaces:**
- Consumes: `ObjectiveView[]` (Task 6)
- Produces: `StageDetailPanel.svelte` with props `{ stageLabel: string; variantLabel: string; objectives: ObjectiveView[]; onChange: (objectiveId: string, value: number) => void; onClose: () => void }`

- [ ] **Step 1: Write the implementation**

Create `src/lib/components/StageDetailPanel.svelte`:

```svelte
<script lang="ts">
  import type { ObjectiveView } from "../types";

  let {
    stageLabel,
    variantLabel,
    objectives,
    onChange,
    onClose,
  }: {
    stageLabel: string;
    variantLabel: string;
    objectives: ObjectiveView[];
    onChange: (objectiveId: string, value: number) => void;
    onClose: () => void;
  } = $props();
</script>

<section class="stage-detail">
  <header>
    <h2>{stageLabel} — {variantLabel}</h2>
    <button type="button" onclick={onClose}>Close</button>
  </header>
  <ul>
    {#each objectives as objective (objective.id)}
      <li>
        {#if objective.groupLabel}
          <span class="group-label">{objective.groupLabel}</span>
        {/if}
        <span class="label">{objective.label}</span>
        {#if objective.kind === "check"}
          <input
            type="checkbox"
            checked={objective.value === 1}
            onchange={(e) => onChange(objective.id, e.currentTarget.checked ? 1 : 0)}
          />
        {:else}
          <input
            type="number"
            min="0"
            max={objective.target ?? undefined}
            value={objective.value}
            onchange={(e) => onChange(objective.id, Number(e.currentTarget.value))}
          />
          <span>/ {objective.target}</span>
        {/if}
        {#if objective.costs.length > 0}
          <span class="costs">
            {objective.costs.map((c) => `${c.label} x${c.qty}`).join(", ")}
          </span>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .stage-detail {
    border: 1px solid #ccc;
    padding: 1rem;
    margin-top: 1rem;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .group-label {
    font-weight: 600;
    margin-right: 0.5rem;
  }
  .costs {
    color: #666;
    margin-left: 0.5rem;
  }
</style>
```

- [ ] **Step 2: Type-check the frontend**

Run: `bun run check`
Expected: no errors referencing `StageDetailPanel.svelte`

- [ ] **Step 3: Commit**

```bash
git add src/lib/components/StageDetailPanel.svelte
git commit -m "feat: add StageDetailPanel objective checklist component"
```

---

### Task 9: `trackerStore`

**Files:**
- Create: `src/lib/trackerStore.svelte.ts`
- Create: `src/lib/trackerStore.test.ts`

**Interfaces:**
- Consumes: `getTrackerView`, `setObjective` from `src/lib/api.ts` (Task 6)
- Produces: `createTrackerStore(trackerId: string)` returning `{ view: TrackerView | null; error: string | null; load(): Promise<void>; update(variantId, stageId, groupId, objectiveId, value): Promise<void> }`

- [ ] **Step 1: Write the failing test**

Create `src/lib/trackerStore.test.ts`:

```ts
import { describe, expect, test, vi, beforeEach } from "vitest";
import { createTrackerStore } from "./trackerStore.svelte";
import * as api from "./api";
import type { TrackerView, StageView } from "./types";

const baseView: TrackerView = {
  id: "t1",
  packId: "ffxiv-zodiac",
  variants: [{ id: "PLD", label: "PLD" }],
  stages: [
    {
      id: "relic",
      label: "Relic",
      locked: false,
      perVariant: [
        {
          variantId: "PLD",
          progress: { done: 0, total: 1 },
          objectives: [
            {
              id: "broken_weapon",
              label: "Recover the broken weapon",
              kind: "check",
              value: 0,
              target: null,
              costs: [],
              groupId: null,
              groupLabel: null,
            },
          ],
        },
      ],
    },
  ],
};

beforeEach(() => {
  vi.restoreAllMocks();
});

describe("createTrackerStore", () => {
  test("load() populates view from getTrackerView", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);

    const store = createTrackerStore("t1");
    await store.load();

    expect(store.view).toEqual(baseView);
    expect(store.error).toBeNull();
  });

  test("update() patches only the affected stage from the server response", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    const updatedStage: StageView = {
      ...baseView.stages[0],
      perVariant: [
        {
          variantId: "PLD",
          progress: { done: 1, total: 1 },
          objectives: [{ ...baseView.stages[0].perVariant[0].objectives[0], value: 1 }],
        },
      ],
    };
    vi.spyOn(api, "setObjective").mockResolvedValue(updatedStage);

    const store = createTrackerStore("t1");
    await store.load();
    await store.update("PLD", "relic", null, "broken_weapon", 1);

    expect(store.view?.stages[0]).toEqual(updatedStage);
    expect(store.error).toBeNull();
  });

  test("update() surfaces a rejected setObjective as an error", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    vi.spyOn(api, "setObjective").mockRejectedValue("value 2 exceeds target 1");

    const store = createTrackerStore("t1");
    await store.load();
    await store.update("PLD", "relic", null, "broken_weapon", 2);

    expect(store.error).toContain("exceeds target");
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `bun run test`
Expected: FAIL — `trackerStore.svelte` does not exist.

- [ ] **Step 3: Write the implementation**

Create `src/lib/trackerStore.svelte.ts`:

```ts
import { getTrackerView, setObjective } from "./api";
import type { TrackerView } from "./types";

export function createTrackerStore(trackerId: string) {
  let view = $state<TrackerView | null>(null);
  let error = $state<string | null>(null);

  async function load() {
    error = null;
    try {
      view = await getTrackerView(trackerId);
    } catch (e) {
      error = String(e);
    }
  }

  async function update(
    variantId: string,
    stageId: string,
    groupId: string | null,
    objectiveId: string,
    value: number,
  ) {
    const current = view;
    if (!current) return;

    error = null;
    try {
      const updatedStage = await setObjective(trackerId, variantId, stageId, groupId, objectiveId, value);
      view = {
        ...current,
        stages: current.stages.map((s) => (s.id === stageId ? updatedStage : s)),
      };
    } catch (e) {
      error = String(e);
    }
  }

  return {
    get view() {
      return view;
    },
    get error() {
      return error;
    },
    load,
    update,
  };
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `bun run test`
Expected: PASS (3 tests)

- [ ] **Step 5: Commit**

```bash
git add src/lib/trackerStore.svelte.ts src/lib/trackerStore.test.ts
git commit -m "feat: add trackerStore with optimistic-free, server-reconciled updates"
```

---

### Task 10: `NewTrackerDialog` & tracker list page

**Files:**
- Create: `src/lib/components/NewTrackerDialog.svelte`
- Modify: `src/routes/+page.svelte` (replace entire file contents)

**Interfaces:**
- Consumes: `listPacks`, `getPackVariants`, `createTracker`, `listTrackers` (Task 6)
- Produces: `/` route listing trackers with a "New tracker" entry point

- [ ] **Step 1: Write `NewTrackerDialog.svelte`**

Create `src/lib/components/NewTrackerDialog.svelte`:

```svelte
<script lang="ts">
  import { listPacks, getPackVariants, createTracker } from "../api";
  import type { PackSummary, VariantOption } from "../types";

  let { onCreated }: { onCreated: (trackerId: string) => void } = $props();

  let packs = $state<PackSummary[]>([]);
  let variants = $state<VariantOption[]>([]);
  let selectedPackId = $state("");
  let selectedVariantIds = $state<string[]>([]);
  let name = $state("");

  listPacks().then((p) => (packs = p));

  async function onPackChange() {
    selectedVariantIds = [];
    variants = selectedPackId ? await getPackVariants(selectedPackId) : [];
  }

  function toggleVariant(id: string) {
    selectedVariantIds = selectedVariantIds.includes(id)
      ? selectedVariantIds.filter((v) => v !== id)
      : [...selectedVariantIds, id];
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const trackerId = await createTracker(selectedPackId, name, selectedVariantIds);
    onCreated(trackerId);
  }
</script>

<form onsubmit={submit}>
  <label>
    Name
    <input bind:value={name} required />
  </label>
  <label>
    Pack
    <select bind:value={selectedPackId} onchange={onPackChange} required>
      <option value="" disabled selected>Choose a pack</option>
      {#each packs as pack (pack.id)}
        <option value={pack.id}>{pack.name}</option>
      {/each}
    </select>
  </label>
  {#if variants.length > 0}
    <fieldset>
      <legend>Variants</legend>
      {#each variants as variant (variant.id)}
        <label>
          <input
            type="checkbox"
            checked={selectedVariantIds.includes(variant.id)}
            onchange={() => toggleVariant(variant.id)}
          />
          {variant.label}
        </label>
      {/each}
    </fieldset>
  {/if}
  <button type="submit" disabled={!selectedPackId || selectedVariantIds.length === 0}>
    Create tracker
  </button>
</form>
```

- [ ] **Step 2: Rewrite the tracker list page**

Replace the full contents of `src/routes/+page.svelte` with:

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { listTrackers } from "$lib/api";
  import type { TrackerSummary } from "$lib/types";
  import NewTrackerDialog from "$lib/components/NewTrackerDialog.svelte";

  let trackers = $state<TrackerSummary[]>([]);
  let showNew = $state(false);

  onMount(async () => {
    trackers = await listTrackers();
  });

  function onCreated(trackerId: string) {
    showNew = false;
    goto(`/tracker/${trackerId}`);
  }
</script>

<main>
  <h1>Trackers</h1>
  <ul>
    {#each trackers as tracker (tracker.id)}
      <li><a href={`/tracker/${tracker.id}`}>{tracker.name}</a></li>
    {/each}
  </ul>
  <button type="button" onclick={() => (showNew = true)}>New tracker</button>
  {#if showNew}
    <NewTrackerDialog {onCreated} />
  {/if}
</main>
```

- [ ] **Step 3: Type-check the frontend**

Run: `bun run check`
Expected: no errors

- [ ] **Step 4: Commit**

```bash
git add src/lib/components/NewTrackerDialog.svelte src/routes/+page.svelte
git commit -m "feat: add tracker list page and new-tracker flow"
```

---

### Task 11: Tracker grid page

**Files:**
- Create: `src/routes/tracker/[id]/+page.svelte`

**Interfaces:**
- Consumes: `createTrackerStore` (Task 9), `TrackerGrid` (Task 7), `StageDetailPanel` (Task 8)
- Produces: `/tracker/[id]` route

- [ ] **Step 1: Write the page**

Create `src/routes/tracker/[id]/+page.svelte`:

```svelte
<script lang="ts">
  import { page } from "$app/stores";
  import { onMount } from "svelte";
  import { createTrackerStore } from "$lib/trackerStore.svelte";
  import TrackerGrid from "$lib/components/TrackerGrid.svelte";
  import StageDetailPanel from "$lib/components/StageDetailPanel.svelte";

  const trackerId = $page.params.id;
  const store = createTrackerStore(trackerId);

  let selected = $state<{ stageId: string; variantId: string } | null>(null);

  onMount(() => store.load());

  function onCellClick(stageId: string, variantId: string) {
    selected = { stageId, variantId };
  }

  function closePanel() {
    selected = null;
  }

  function onChange(objectiveId: string, value: number) {
    if (!selected || !activeCell) return;
    const objective = activeCell.objectives.find((o) => o.id === objectiveId);
    if (!objective) return;
    store.update(selected.variantId, selected.stageId, objective.groupId, objectiveId, value);
  }

  let activeStage = $derived(
    selected && store.view ? store.view.stages.find((s) => s.id === selected.stageId) ?? null : null,
  );
  let activeCell = $derived(
    activeStage && selected ? activeStage.perVariant.find((p) => p.variantId === selected.variantId) ?? null : null,
  );
</script>

<main>
  {#if store.error}
    <p class="error">{store.error}</p>
  {/if}

  {#if store.view}
    <TrackerGrid view={store.view} {onCellClick} />
  {/if}

  {#if activeStage && activeCell && selected}
    <StageDetailPanel
      stageLabel={activeStage.label}
      variantLabel={selected.variantId}
      objectives={activeCell.objectives}
      {onChange}
      onClose={closePanel}
    />
  {/if}
</main>

<style>
  .error {
    color: #b00020;
  }
</style>
```

- [ ] **Step 2: Type-check the frontend**

Run: `bun run check`
Expected: no errors

- [ ] **Step 3: Commit**

```bash
git add "src/routes/tracker/[id]/+page.svelte"
git commit -m "feat: add tracker grid page wiring store, grid, and detail panel"
```

---

### Task 12: Manual end-to-end verification

**Files:** none (manual verification only)

**Interfaces:** none — this task exercises Tasks 1-11 together through the real app

- [ ] **Step 1: Launch the app**

Use the `run` skill/workflow to start the Tauri app in dev mode.

- [ ] **Step 2: Create a multi-variant tracker**

From the `/` page, click "New tracker", select the `ffxiv-zodiac` pack, choose at least two variants (e.g. PLD and WAR), name it, and submit. Confirm it navigates to `/tracker/<id>` and the grid renders one row per stage and one column per selected variant, with Relic showing non-zero totals and all other stages locked.

- [ ] **Step 3: Drive progress and confirm locking unlocks correctly**

Click a Relic cell, check off its boxes and bump its counters until that cell's fraction reads `n/n` for every selected variant. Confirm the Zenith row's `locked` styling clears once every variant's Relic stage is complete.

- [ ] **Step 4: Confirm independent per-variant state**

Toggle an objective for PLD only and confirm WAR's cell in the same stage is unaffected.

- [ ] **Step 5: Confirm persistence**

Close the app fully and relaunch it via the `run` workflow. Open the same tracker from `/` and confirm all progress toggled in Steps 3-4 is still present.

- [ ] **Step 6: Confirm bounds validation**

Attempt to set a counter objective's value above its `target` (e.g. via the number input). Confirm the UI surfaces an error message rather than silently accepting the value.

No commit for this task — it is verification, not a code change. If any step fails, open a follow-up task to fix the underlying code before considering this plan complete.
