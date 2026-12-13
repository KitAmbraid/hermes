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
pub fn list_packs(state: State<'_, AppState>) -> Vec<PackSummary> {
    let reg = state.packs.read().unwrap_or_else(|e| e.into_inner());
    reg.loaded()
        .map(|l| PackSummary {
            id: l.pack.pack.clone(),
            name: l.pack.name.clone(),
            game: l.pack.game.clone(),
            version: l.pack.version,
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
    let pack = find_pack(&state, &pack_id)?;
    Ok(pack
        .variants
        .iter()
        .map(|v| VariantOption {
            id: v.id.clone(),
            label: v.id.clone(),
        })
        .collect())
}

#[tauri::command]
pub async fn create_tracker(
    state: State<'_, AppState>,
    pack_id: String,
    name: String,
    variant_ids: Vec<String>,
) -> Result<String, String> {
    let pack = find_pack(&state, &pack_id)?;
    // New trackers start with their variants in the pack's order; the user can reorder them later.
    let mut variant_ids = variant_ids;
    variant_ids.sort_by_key(|id| {
        pack.variants
            .iter()
            .position(|v| &v.id == id)
            .unwrap_or(usize::MAX)
    });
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
            let view = view::build_tracker_view(&row.id, pack, variant_ids, progress);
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
    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(view::build_tracker_view(
        &tracker_id,
        &pack,
        &variant_ids,
        &progress,
    ))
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

    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    // Return the whole view: finishing one stage can unlock later stages.
    Ok(view::build_tracker_view(
        &tracker_id,
        &pack,
        &variant_ids,
        &progress,
    ))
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

    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(view::build_tracker_view(
        &tracker_id,
        &pack,
        &variant_ids,
        &progress,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{Objective, ObjectiveKind, Pack, SlotRule, Stage, Variant};
    use std::collections::HashMap;

    fn check(id: &str) -> Objective {
        Objective {
            id: id.into(),
            kind: ObjectiveKind::Check,
            name: id.into(),
            target: None,
            duty: None,
            source: None,
            note: None,
            costs: vec![],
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
            slot_rule: SlotRule::OneVariantPerStage,
            variants: vec![Variant {
                id: "PLD".into(),
                skip_stages: vec![],
                attrs: HashMap::new(),
            }],
            duties: HashMap::new(),
            items: vec![],
            stages: vec![Stage {
                id: "s".into(),
                name: "S".into(),
                objectives: vec![check("a"), check("b"), check("c")],
                groups: vec![],
                costs: vec![],
                requires: None,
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
}
