use crate::pack::{self, ObjectiveKind};
use crate::view::{self, StageView, TrackerView};
use crate::{db, AppState};
use serde::Serialize;
use tauri::{Manager, State};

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

fn resolve_packs_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    app.path()
        .resolve("packs", tauri::path::BaseDirectory::Resource)
        .unwrap_or_else(|_| pack::packs_dir())
}

fn load_pack_by_id(app: &tauri::AppHandle, pack_id: &str) -> Result<pack::Pack, String> {
    pack::list_pack_files(&resolve_packs_dir(app))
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
pub fn list_packs(app: tauri::AppHandle) -> Vec<PackSummary> {
    pack::list_pack_files(&resolve_packs_dir(&app))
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
pub fn get_pack_variants(app: tauri::AppHandle, pack_id: String) -> Result<Vec<VariantOption>, String> {
    let pack = load_pack_by_id(&app, &pack_id)?;
    Ok(pack
        .variants
        .into_iter()
        .map(|v| VariantOption { id: v.id.clone(), label: v.id })
        .collect())
}

#[tauri::command]
pub async fn create_tracker(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
    name: String,
    variant_ids: Vec<String>,
) -> Result<String, String> {
    load_pack_by_id(&app, &pack_id)?;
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
pub async fn get_tracker_view(app: tauri::AppHandle, state: State<'_, AppState>, tracker_id: String) -> Result<TrackerView, String> {
    let tracker = db::get_tracker(&state.pool, &tracker_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "tracker not found".to_string())?;
    let pack = load_pack_by_id(&app, &tracker.pack_id)?;
    let variant_ids = db::get_tracker_variant_ids(&state.pool, &tracker_id).await.map_err(|e| e.to_string())?;
    let progress = db::get_progress_map(&state.pool, &tracker_id).await.map_err(|e| e.to_string())?;
    Ok(view::build_tracker_view(&tracker_id, &pack, &variant_ids, &progress))
}

#[tauri::command]
pub async fn set_objective(
    app: tauri::AppHandle,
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
    let pack = load_pack_by_id(&app, &tracker.pack_id)?;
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
