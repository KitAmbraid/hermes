use crate::ops::{self, AddPreview, PackChange, Pending, PendingAction, compare_registries};
use crate::pack::PackType;
use crate::registry::{PackEntry, PackRegistry, fingerprint};
use crate::validate::Problem;
use crate::{AppState, db};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReloadOutcome {
    Applied {
        changes: Vec<PackChange>,
    },
    NeedsConfirm {
        token: String,
        changes: Vec<PackChange>,
    },
}

/// Removes and returns the pending preview, but only when `token` is its token.
/// The slot is cleared either way, so a stale token also discards the newer preview.
pub fn take_pending(slot: &Mutex<Option<Pending>>, token: &str) -> Option<Pending> {
    let taken = slot.lock().ok()?.take();
    taken.filter(|p| p.token == token)
}

#[tauri::command]
pub async fn reload_packs(state: State<'_, AppState>) -> Result<ReloadOutcome, String> {
    let counts = db::tracker_counts_by_pack(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    // Fingerprint first: an edit between the two reads makes apply stale.
    let folder = fingerprint(&state.packs_dir);
    let mut next = PackRegistry::scan(&state.packs_dir);
    let changes = {
        let current = state
            .packs
            .read()
            .map_err(|_| "pack registry unavailable".to_string())?;
        next.reject_type_changes(&current, &state.packs_dir);
        compare_registries(&current, &next, &counts)
    };
    if !changes.iter().any(|c| c.needs_confirm) {
        *state
            .packs
            .write()
            .map_err(|_| "pack registry unavailable".to_string())? = next;
        // Any earlier preview was built against the old registry.
        *state
            .pending
            .lock()
            .map_err(|_| "pending state unavailable".to_string())? = None;
        return Ok(ReloadOutcome::Applied { changes });
    }
    let token = uuid::Uuid::new_v4().to_string();
    let pending = Pending {
        token: token.clone(),
        folder,
        action: PendingAction::Reload { next },
    };
    *state
        .pending
        .lock()
        .map_err(|_| "pending state unavailable".to_string())? = Some(pending);
    Ok(ReloadOutcome::NeedsConfirm { token, changes })
}

#[tauri::command]
pub async fn preview_add(state: State<'_, AppState>, path: String) -> Result<AddPreview, String> {
    let counts = db::tracker_counts_by_pack(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    let (preview, pending) = {
        let reg = state
            .packs
            .read()
            .map_err(|_| "pack registry unavailable".to_string())?;
        ops::preview_add(&reg, &state.packs_dir, std::path::Path::new(&path), &counts)
    };
    // Replaces any earlier preview, making its token stale.
    *state
        .pending
        .lock()
        .map_err(|_| "pending state unavailable".to_string())? = pending;
    Ok(preview)
}

#[tauri::command]
pub fn apply_pending(state: State<'_, AppState>, token: String) -> Result<(), String> {
    let pending = take_pending(&state.pending, &token).ok_or_else(|| "stale".to_string())?;
    // Held across the apply (no await here), so the install builds on the
    // registry it replaces.
    let mut packs = state.packs.write().map_err(registry_err)?;
    match ops::apply_pending(pending, &state.packs_dir, &packs) {
        Ok(next) => {
            *packs = next;
            Ok(())
        }
        Err(ops::ApplyError::Stale) => Err("stale".to_string()),
        Err(ops::ApplyError::Io(e)) => Err(e),
    }
}

#[tauri::command]
pub fn cancel_pending(state: State<'_, AppState>) {
    if let Ok(mut slot) = state.pending.lock() {
        *slot = None;
    }
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PackEntryView {
    Loaded {
        file_name: String,
        id: String,
        name: String,
        game: String,
        version: u32,
        variant_count: usize,
        stage_count: usize,
        tracker_count: usize,
    },
    Failed {
        file_name: String,
        problems: Vec<Problem>,
        declared_id: Option<String>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackLibrary {
    pub dir: String,
    pub entries: Vec<PackEntryView>,
}

pub fn library_view(
    reg: &PackRegistry,
    dir: &Path,
    counts: &HashMap<String, usize>,
) -> PackLibrary {
    let entries = reg
        .entries
        .iter()
        .map(|e| match e {
            PackEntry::Loaded(l) => PackEntryView::Loaded {
                file_name: l.file_name.clone(),
                id: l.pack.pack.clone(),
                name: l.pack.name.clone(),
                game: l.pack.game.clone(),
                version: l.pack.version,
                // A kanban pack's internal variant isn't one the user sees.
                variant_count: match l.pack.pack_type {
                    PackType::Variants => l.pack.variants.len(),
                    PackType::Kanban => 0,
                },
                stage_count: l.pack.stages.len(),
                tracker_count: counts.get(&l.pack.pack).copied().unwrap_or(0),
            },
            PackEntry::Failed(f) => PackEntryView::Failed {
                file_name: f.file_name.clone(),
                problems: f.problems.clone(),
                declared_id: f.declared_id.clone(),
            },
        })
        .collect();
    PackLibrary {
        dir: dir.display().to_string(),
        entries,
    }
}

/// The path of a registry entry's file. Rejects names that aren't in the registry,
/// which keeps frontend-supplied names from escaping the packs folder.
pub fn entry_path(reg: &PackRegistry, dir: &Path, file_name: &str) -> Result<PathBuf, String> {
    if reg.entries.iter().any(|e| e.file_name() == file_name) {
        Ok(dir.join(file_name))
    } else {
        Err("unknown pack file".to_string())
    }
}

fn registry_err<T>(_: T) -> String {
    "pack registry unavailable".to_string()
}

fn clear_pending(state: &AppState) {
    if let Ok(mut slot) = state.pending.lock() {
        *slot = None;
    }
}

fn remove_entry(state: &AppState, file_name: &str, permanent: bool) -> Result<(), String> {
    let path = {
        let reg = state.packs.read().map_err(registry_err)?;
        entry_path(&reg, &state.packs_dir, file_name)?
    };
    ops::remove_file(&path, permanent).map_err(|e| match e {
        ops::RemoveFileError::TrashUnavailable => "trash_unavailable".to_string(),
        ops::RemoveFileError::Io(m) => m,
    })
}

#[tauri::command]
pub async fn remove_pack(
    state: State<'_, AppState>,
    pack_id: String,
    delete_trackers: bool,
    permanent: bool,
) -> Result<(), String> {
    remove_loaded_pack(&state, &pack_id, delete_trackers, permanent).await
}

/// Removes a Loaded pack's file (already gone counts as removed, so a retry after
/// a failed tracker delete completes), then its trackers if asked.
async fn remove_loaded_pack(
    state: &AppState,
    pack_id: &str,
    delete_trackers: bool,
    permanent: bool,
) -> Result<(), String> {
    let file_name = {
        let reg = state.packs.read().map_err(registry_err)?;
        reg.loaded()
            .find(|l| l.pack.pack == pack_id)
            .map(|l| l.file_name.clone())
            .ok_or_else(|| "unknown pack".to_string())?
    };
    remove_entry(state, &file_name, permanent)?;
    if delete_trackers {
        db::delete_trackers_for_pack(&state.pool, pack_id)
            .await
            .map_err(|e| e.to_string())?;
    }
    // No rescan: other folder edits stay unapplied until a reviewed reload.
    state
        .packs
        .write()
        .map_err(registry_err)?
        .remove_file(&file_name);
    clear_pending(state);
    Ok(())
}

#[tauri::command]
pub fn remove_failed_file(
    state: State<'_, AppState>,
    file_name: String,
    permanent: bool,
) -> Result<(), String> {
    remove_entry(&state, &file_name, permanent)?;
    state
        .packs
        .write()
        .map_err(registry_err)?
        .remove_file(&file_name);
    clear_pending(&state);
    Ok(())
}

#[tauri::command]
pub fn reveal_pack_file(
    app: AppHandle,
    state: State<'_, AppState>,
    file_name: String,
) -> Result<(), String> {
    let path = {
        let reg = state.packs.read().map_err(registry_err)?;
        entry_path(&reg, &state.packs_dir, &file_name)?
    };
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_packs_dir(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    app.opener()
        .open_path(state.packs_dir.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_pack_entries(state: State<'_, AppState>) -> Result<PackLibrary, String> {
    let counts = db::tracker_counts_by_pack(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    let reg = state.packs.read().map_err(registry_err)?;
    Ok(library_view(&reg, &state.packs_dir, &counts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scanned(files: &[(&str, &str)]) -> (PathBuf, PackRegistry) {
        let dir = std::env::temp_dir().join(format!("hermes-pc-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in files {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let reg = PackRegistry::scan(&dir);
        (dir, reg)
    }

    fn zodiac() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../packs/ffxiv-zodiac.yaml"
        ))
        .unwrap()
    }

    #[test]
    fn file_name_not_in_registry_is_rejected() {
        let (dir, reg) = scanned(&[("z.yaml", &zodiac())]);
        assert_eq!(
            entry_path(&reg, &dir, "z.yaml").unwrap(),
            dir.join("z.yaml")
        );
        assert!(entry_path(&reg, &dir, "../etc/passwd").is_err());
        assert!(entry_path(&reg, &dir, "other.yaml").is_err());
    }

    #[test]
    fn list_view_counts_trackers() {
        let (dir, reg) = scanned(&[("bad.yaml", "nope: ["), ("z.yaml", &zodiac())]);
        let counts = HashMap::from([("ffxiv-zodiac".to_string(), 3)]);
        let lib = library_view(&reg, &dir, &counts);
        assert_eq!(lib.entries.len(), 2);
        assert!(matches!(
            &lib.entries[0],
            PackEntryView::Failed { file_name, .. } if file_name == "bad.yaml"
        ));
        assert!(matches!(
            &lib.entries[1],
            PackEntryView::Loaded { tracker_count: 3, id, .. } if id == "ffxiv-zodiac"
        ));
    }

    #[test]
    fn kanban_pack_has_no_variant_count() {
        let coral = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../packs/coral-island-research.yaml"),
        )
        .unwrap();
        let (dir, reg) = scanned(&[("c.yaml", &coral)]);
        let lib = library_view(&reg, &dir, &HashMap::new());
        assert!(matches!(
            &lib.entries[0],
            PackEntryView::Loaded { variant_count: 0, stage_count, .. } if *stage_count > 1
        ));
    }

    async fn state_with(files: &[(&str, &str)]) -> AppState {
        let (packs_dir, reg) = scanned(files);
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        AppState {
            pool,
            packs: std::sync::RwLock::new(reg),
            packs_dir,
            pending: Mutex::new(None),
        }
    }

    #[tokio::test]
    async fn remove_retry_after_file_is_already_gone_completes() {
        for permanent in [true, false] {
            let state = state_with(&[("z.yaml", &zodiac())]).await;
            db::create_tracker(&state.pool, "ffxiv-zodiac", "Mine", &["PLD".into()])
                .await
                .unwrap();
            // An earlier attempt removed the file, then failed before the rest.
            std::fs::remove_file(state.packs_dir.join("z.yaml")).unwrap();
            remove_loaded_pack(&state, "ffxiv-zodiac", true, permanent)
                .await
                .unwrap();
            assert!(db::list_trackers(&state.pool).await.unwrap().is_empty());
            assert!(state.packs.read().unwrap().entries.is_empty());
        }
    }

    fn pending(token: &str) -> Pending {
        Pending {
            token: token.to_string(),
            folder: Default::default(),
            action: PendingAction::Reload {
                next: PackRegistry::default(),
            },
        }
    }

    #[test]
    fn second_preview_makes_first_token_stale() {
        let slot = Mutex::new(Some(pending("A")));
        *slot.lock().unwrap() = Some(pending("B"));
        assert!(take_pending(&slot, "A").is_none());
        assert!(slot.lock().unwrap().is_none());
    }

    #[test]
    fn matching_token_is_taken_and_clears_slot() {
        let slot = Mutex::new(Some(pending("A")));
        assert_eq!(take_pending(&slot, "A").unwrap().token, "A");
        assert!(slot.lock().unwrap().is_none());
    }
}
