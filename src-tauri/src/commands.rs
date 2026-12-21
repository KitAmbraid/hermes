use crate::pack::{self, ObjectiveKind};
use crate::view::{self, ProgressMap, TrackerView};
use crate::{AppState, db};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSummary {
    pub id: String,
    pub name: String,
    pub game: String,
    pub version: u32,
    pub pack_type: pack::PackType,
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
    pub variant_count: usize,
    /// `None` when the pack is not installed.
    pub percent_done: Option<u32>,
    pub pack_missing: bool,
    /// `None` when the pack is not installed.
    pub pack_type: Option<pack::PackType>,
}

/// Clones the pack out and releases the lock, so callers can `.await` freely.
pub fn find_pack(state: &AppState, pack_id: &str) -> Result<Arc<pack::Pack>, String> {
    state
        .packs
        .read()
        .map_err(|_| "pack registry unavailable".to_string())?
        .pack(pack_id)
        .ok_or_else(|| format!("pack not found: {pack_id}"))
}

fn find_objective<'a>(
    stage: &'a pack::Stage,
    group_id: Option<&str>,
    objective_id: &str,
) -> Option<&'a pack::Objective> {
    stage
        .steps()
        .find(|(g, o)| g.map(|g| g.id.as_str()) == group_id && o.id == objective_id)
        .map(|(_, o)| o)
}

#[tauri::command]
pub fn list_packs(state: State<'_, AppState>) -> Vec<PackSummary> {
    let reg = state.packs.read().unwrap_or_else(|e| e.into_inner());
    reg.loaded()
        .map(|l| PackSummary {
            id: l.pack.pack.clone(),
            name: l.pack.name.clone(),
            game: l.pack.game.clone(),
            version: l.pack.version,
            pack_type: l.pack.pack_type,
        })
        .collect()
}

#[tauri::command]
pub fn get_packs_dir(state: State<'_, AppState>) -> String {
    state.packs_dir.to_string_lossy().into_owned()
}

#[tauri::command]
pub fn get_pack_variants(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<Vec<VariantOption>, String> {
    Ok(variant_options(&*find_pack(&state, &pack_id)?))
}

/// The variants a new tracker can pick from; none for a kanban pack.
fn variant_options(pack: &pack::Pack) -> Vec<VariantOption> {
    if pack.pack_type == pack::PackType::Kanban {
        return Vec::new();
    }
    pack.variants
        .iter()
        .map(|v| VariantOption {
            id: v.id.clone(),
            label: v.id.clone(),
        })
        .collect()
}

/// The variants a new tracker stores: the internal one for a kanban pack,
/// else the picked ones in the pack's order (the user can reorder them later).
fn tracker_variants(pack: &pack::Pack, mut variant_ids: Vec<String>) -> Vec<String> {
    if pack.pack_type == pack::PackType::Kanban {
        return vec![pack::KANBAN_VARIANT.to_string()];
    }
    variant_ids.sort_by_key(|id| {
        pack.variants
            .iter()
            .position(|v| &v.id == id)
            .unwrap_or(usize::MAX)
    });
    variant_ids
}

fn note_stage(pack: &pack::Pack, stage_id: &str) -> Result<(), String> {
    if pack.stages.iter().any(|s| s.id == stage_id) {
        Ok(())
    } else {
        Err(format!("stage {stage_id} not in pack"))
    }
}

#[tauri::command]
pub async fn create_tracker(
    state: State<'_, AppState>,
    pack_id: String,
    name: String,
    variant_ids: Vec<String>,
) -> Result<String, String> {
    let pack = find_pack(&state, &pack_id)?;
    let variant_ids = tracker_variants(&pack, variant_ids);
    db::create_tracker(&state.pool, &pack_id, &name, &variant_ids)
        .await
        .map_err(|e| e.to_string())
}

fn summarize(
    row: db::TrackerRow,
    pack: Option<&pack::Pack>,
    variant_ids: &[String],
    progress: &ProgressMap,
) -> TrackerSummary {
    let (variant_count, percent_done) = match pack {
        None => (variant_ids.len(), None),
        Some(pack) => {
            let view =
                view::build_tracker_view(&row.id, pack, variant_ids, progress, &view::Notes::new());
            let overall = view::overall_progress(&view);
            let percent = if overall.total == 0 {
                0
            } else {
                (overall.done as f64 * 100.0 / overall.total as f64).round() as u32
            };
            (view.variants.len(), Some(percent))
        }
    };
    TrackerSummary {
        id: row.id,
        pack_id: row.pack_id,
        name: row.name,
        created_at: row.created_at,
        variant_count,
        percent_done,
        pack_missing: pack.is_none(),
        pack_type: pack.map(|p| p.pack_type),
    }
}

#[tauri::command]
pub async fn list_trackers(state: State<'_, AppState>) -> Result<Vec<TrackerSummary>, String> {
    let rows = db::list_trackers(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        // Clone the Arc out first; the registry lock must not be held across an await.
        let pack = find_pack(&state, &row.pack_id).ok();
        let variant_ids = db::get_tracker_variant_ids(&state.pool, &row.id)
            .await
            .map_err(|e| e.to_string())?;
        let progress = db::get_progress_map(&state.pool, &row.id)
            .await
            .map_err(|e| e.to_string())?;
        out.push(summarize(row, pack.as_deref(), &variant_ids, &progress));
    }
    Ok(out)
}

#[tauri::command]
pub async fn delete_tracker(state: State<'_, AppState>, tracker_id: String) -> Result<(), String> {
    db::delete_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())
}

/// The tracker's view as stored now: variants, progress and notes.
async fn load_view(
    state: &AppState,
    tracker_id: &str,
    pack: &pack::Pack,
) -> Result<TrackerView, String> {
    let variant_ids = db::get_tracker_variant_ids(&state.pool, tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let notes = db::get_stage_notes(&state.pool, tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let open_groups = db::get_open_groups(&state.pool, tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let mut view = view::build_tracker_view(tracker_id, pack, &variant_ids, &progress, &notes);
    view::apply_open_groups(&mut view, &open_groups);
    Ok(view)
}

/// Remembers whether a group is open in the stage panel for one variant.
#[tauri::command]
pub async fn set_group_open(
    state: State<'_, AppState>,
    tracker_id: String,
    variant_id: String,
    stage_id: String,
    group_id: String,
    open: bool,
) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = find_pack(&state, &tracker.pack_id)?;
    pack.stages
        .iter()
        .find(|s| s.id == stage_id)
        .ok_or_else(|| "stage not found".to_string())?
        .group(&group_id)
        .ok_or_else(|| "group not found".to_string())?;
    db::set_group_open(
        &state.pool,
        &tracker_id,
        &variant_id,
        &stage_id,
        &group_id,
        open,
    )
    .await
    .map_err(|e| e.to_string())?;
    load_view(&state, &tracker_id, &pack).await
}

#[tauri::command]
pub async fn set_stage_note(
    state: State<'_, AppState>,
    tracker_id: String,
    stage_id: String,
    text: String,
) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = find_pack(&state, &tracker.pack_id)?;
    note_stage(&pack, &stage_id)?;
    db::set_stage_note(&state.pool, &tracker_id, &stage_id, &text)
        .await
        .map_err(|e| e.to_string())?;
    load_view(&state, &tracker_id, &pack).await
}

#[tauri::command]
pub async fn get_tracker_view(
    state: State<'_, AppState>,
    tracker_id: String,
) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = find_pack(&state, &tracker.pack_id)?;
    load_view(&state, &tracker_id, &pack).await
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
) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = find_pack(&state, &tracker.pack_id)?;
    let stage = pack
        .stages
        .iter()
        .find(|s| s.id == stage_id)
        .ok_or_else(|| "stage not found".to_string())?;
    if pack
        .variants
        .iter()
        .find(|v| v.id == variant_id)
        .is_some_and(|v| v.skips(&stage_id))
    {
        return Err(format!("{variant_id} skips stage {stage_id}"));
    }
    let objective = find_objective(stage, group_id.as_deref(), &objective_id)
        .ok_or_else(|| "objective not found".to_string())?;

    let max = objective_max(objective);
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

    // Return the whole view: finishing one stage can unlock later stages.
    load_view(&state, &tracker_id, &pack).await
}

fn objective_max(objective: &pack::Objective) -> u32 {
    match objective.kind {
        ObjectiveKind::Check => 1,
        ObjectiveKind::Counter => objective.target.unwrap_or(0),
        // Steps never are groups; a group holds no value of its own.
        ObjectiveKind::Group => 0,
    }
}

/// The writes that mark every objective of a stage done for one variant, as
/// `(group_id, objective_id, value)`; with `group_id`, only that group's steps.
/// Refuses skipped and locked cells.
fn plan_completion(
    pack: &pack::Pack,
    variant_ids: &[String],
    progress: &ProgressMap,
    variant_id: &str,
    stage_id: &str,
    group_id: Option<&str>,
) -> Result<Vec<(String, String, i64)>, String> {
    let stage = pack
        .stages
        .iter()
        .find(|s| s.id == stage_id)
        .ok_or_else(|| "stage not found".to_string())?;
    if !variant_ids.iter().any(|v| v == variant_id) {
        return Err("variant not in tracker".to_string());
    }
    if pack
        .variants
        .iter()
        .find(|v| v.id == variant_id)
        .is_some_and(|v| v.skips(stage_id))
    {
        return Err(format!("{variant_id} skips stage {stage_id}"));
    }
    // The view owns the unlock rules, so ask it rather than repeat them.
    let view = view::build_tracker_view("", pack, variant_ids, progress, &view::Notes::new());
    let locked = view
        .stages
        .iter()
        .find(|s| s.id == stage_id)
        .and_then(|s| s.per_variant.iter().find(|c| c.variant_id == variant_id))
        .is_none_or(|c| c.locked);
    if locked {
        return Err(format!("stage {stage_id} is locked for {variant_id}"));
    }

    if let Some(group_id) = group_id
        && stage.group(group_id).is_none()
    {
        return Err("group not found".to_string());
    }

    Ok(stage
        .steps()
        .filter(|(g, _)| group_id.is_none() || g.map(|g| g.id.as_str()) == group_id)
        .map(|(g, o)| {
            let group_id = g.map_or(String::new(), |g| g.id.clone());
            (group_id, o.id.clone(), objective_max(o) as i64)
        })
        .collect())
}

#[tauri::command]
pub async fn complete_stage(
    state: State<'_, AppState>,
    tracker_id: String,
    variant_id: String,
    stage_id: String,
    group_id: Option<String>,
) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = find_pack(&state, &tracker.pack_id)?;
    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;

    let writes = plan_completion(
        &pack,
        &variant_ids,
        &progress,
        &variant_id,
        &stage_id,
        group_id.as_deref(),
    )?;
    db::set_progress_many(&state.pool, &tracker_id, &variant_id, &stage_id, &writes)
        .await
        .map_err(|e| e.to_string())?;

    load_view(&state, &tracker_id, &pack).await
}

#[tauri::command]
pub async fn reorder_variants(
    state: State<'_, AppState>,
    tracker_id: String,
    variant_ids: Vec<String>,
) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = find_pack(&state, &tracker.pack_id)?;
    db::set_variant_order(&state.pool, &tracker_id, &variant_ids)
        .await
        .map_err(|e| e.to_string())?;

    load_view(&state, &tracker_id, &pack).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{Objective, ObjectiveKind, Pack, PackType, Stage, Variant};
    use std::collections::HashMap;

    fn check(id: &str) -> Objective {
        Objective {
            id: id.into(),
            kind: ObjectiveKind::Check,
            name: id.into(),
            target: None,
            source: None,
            note: None,
            costs: vec![],
            objectives: vec![],
        }
    }

    fn group(id: &str, objectives: Vec<Objective>) -> Objective {
        Objective {
            kind: ObjectiveKind::Group,
            objectives,
            ..check(id)
        }
    }

    /// One stage with three checks, so each variant has 3 steps.
    fn pack() -> Pack {
        Pack {
            pack: "p".into(),
            version: 1,
            name: "P".into(),
            game: "G".into(),
            source: None,
            pack_type: PackType::Variants,
            variants: vec![Variant {
                id: "PLD".into(),
                skip_stages: vec![],
                attrs: HashMap::new(),
            }],
            stages: vec![Stage {
                id: "s".into(),
                name: "S".into(),
                objectives: vec![check("a"), check("b"), check("c")],
                costs: vec![],
                requires: vec![],
                ordered: false,
            }],
        }
    }

    fn row() -> db::TrackerRow {
        db::TrackerRow {
            id: "t".into(),
            pack_id: "p".into(),
            name: "T".into(),
            created_at: "now".into(),
        }
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn summary_percent_rounds() {
        let mut progress = ProgressMap::new();
        progress.insert(("PLD".into(), "s".into(), "".into(), "a".into()), 1);
        let s = summarize(row(), Some(&pack()), &ids(&["PLD"]), &progress);
        assert_eq!(s.percent_done, Some(33));
        assert_eq!(s.variant_count, 1);
        assert!(!s.pack_missing);
    }

    #[test]
    fn summary_missing_pack() {
        let s = summarize(row(), None, &ids(&["PLD", "WAR"]), &ProgressMap::new());
        assert_eq!(s.percent_done, None);
        assert!(s.pack_missing);
        assert_eq!(s.variant_count, 2);
    }

    #[test]
    fn summary_zero_total_is_zero_percent() {
        // The tracker's only variant is no longer in the pack.
        let s = summarize(row(), Some(&pack()), &ids(&["GONE"]), &ProgressMap::new());
        assert_eq!(s.percent_done, Some(0));
        assert_eq!(s.variant_count, 0);
        assert!(!s.pack_missing);
    }

    fn counter(id: &str, target: Option<u32>) -> Objective {
        Objective {
            kind: ObjectiveKind::Counter,
            target,
            ..check(id)
        }
    }

    /// `pack()` plus a WAR that skips `s`, and a stage `s2` that requires `s`,
    /// with an untargeted counter `u` and a group `g` holding counter `x` (target 3).
    fn completion_pack() -> Pack {
        let mut p = pack();
        p.variants.push(Variant {
            id: "WAR".into(),
            skip_stages: vec!["s".into()],
            attrs: HashMap::new(),
        });
        p.stages.push(Stage {
            id: "s2".into(),
            name: "S2".into(),
            objectives: vec![counter("u", None), group("g", vec![counter("x", Some(3))])],
            costs: vec![],
            requires: vec!["s".into()],
            ordered: false,
        });
        p
    }

    fn w(g: &str, o: &str, v: i64) -> (String, String, i64) {
        (g.to_string(), o.to_string(), v)
    }

    /// Progress where PLD has finished stage `s`, so `s2` is unlocked.
    fn s_done() -> ProgressMap {
        let mut progress = ProgressMap::new();
        for o in ["a", "b", "c"] {
            progress.insert(("PLD".into(), "s".into(), "".into(), o.into()), 1);
        }
        progress
    }

    #[test]
    fn plan_completion_sets_every_objective_to_max() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &ProgressMap::new(),
            "PLD",
            "s",
            None,
        );
        assert_eq!(plan, Ok(vec![w("", "a", 1), w("", "b", 1), w("", "c", 1)]));
    }

    #[test]
    fn plan_completion_includes_groups() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &s_done(),
            "PLD",
            "s2",
            None,
        )
        .unwrap();
        assert!(plan.contains(&w("g", "x", 3)), "{plan:?}");
    }

    #[test]
    fn plan_completion_untargeted_counter_is_zero() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &s_done(),
            "PLD",
            "s2",
            None,
        )
        .unwrap();
        assert!(plan.contains(&w("", "u", 0)), "{plan:?}");
        assert_eq!(plan.len(), 2);
    }

    #[test]
    fn plan_completion_rejects_skipped() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD", "WAR"]),
            &ProgressMap::new(),
            "WAR",
            "s",
            None,
        );
        assert_eq!(plan, Err("WAR skips stage s".to_string()));
    }

    #[test]
    fn plan_completion_rejects_locked() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &ProgressMap::new(),
            "PLD",
            "s2",
            None,
        );
        assert_eq!(plan, Err("stage s2 is locked for PLD".to_string()));
    }

    #[test]
    fn plan_completion_rejects_variant_not_in_tracker() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &ProgressMap::new(),
            "WAR",
            "s2",
            None,
        );
        assert_eq!(plan, Err("variant not in tracker".to_string()));
    }

    #[test]
    fn plan_completion_of_a_group_writes_only_its_steps() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &s_done(),
            "PLD",
            "s2",
            Some("g"),
        );
        assert_eq!(plan, Ok(vec![w("g", "x", 3)]));
    }

    #[test]
    fn plan_completion_rejects_unknown_group() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &s_done(),
            "PLD",
            "s2",
            Some("nope"),
        );
        assert_eq!(plan, Err("group not found".to_string()));
    }

    #[test]
    fn plan_completion_of_a_group_rejects_locked() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &ProgressMap::new(),
            "PLD",
            "s2",
            Some("g"),
        );
        assert_eq!(plan, Err("stage s2 is locked for PLD".to_string()));
    }

    #[test]
    fn plan_completion_rejects_unknown_stage() {
        let plan = plan_completion(
            &completion_pack(),
            &ids(&["PLD"]),
            &ProgressMap::new(),
            "PLD",
            "nope",
            None,
        );
        assert_eq!(plan, Err("stage not found".to_string()));
    }

    fn kanban() -> Pack {
        let mut p = pack();
        p.pack_type = PackType::Kanban;
        p.variants = vec![Variant::kanban()];
        p
    }

    #[test]
    fn kanban_tracker_uses_internal_variant() {
        assert_eq!(tracker_variants(&kanban(), vec![]), ids(&["_"]));
        assert_eq!(tracker_variants(&kanban(), ids(&["PLD"])), ids(&["_"]));
        assert_eq!(tracker_variants(&pack(), ids(&["PLD"])), ids(&["PLD"]));
    }

    #[test]
    fn set_stage_note_rejects_unknown_stage() {
        assert_eq!(
            note_stage(&kanban(), "nope"),
            Err("stage nope not in pack".to_string())
        );
        assert_eq!(note_stage(&kanban(), "s"), Ok(()));
    }

    #[test]
    fn kanban_pack_lists_no_variants_to_pick() {
        assert!(variant_options(&kanban()).is_empty());
        assert_eq!(variant_options(&pack()).len(), 1);
    }

    #[test]
    fn summary_carries_pack_type() {
        let s = summarize(row(), Some(&kanban()), &ids(&["_"]), &ProgressMap::new());
        assert_eq!(s.pack_type, Some(PackType::Kanban));
        let s = summarize(row(), None, &ids(&["_"]), &ProgressMap::new());
        assert_eq!(s.pack_type, None);
    }
}
