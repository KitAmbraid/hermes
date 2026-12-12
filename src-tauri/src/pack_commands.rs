use crate::ops::{self, AddPreview, PackChange, Pending, PendingAction, compare_registries};
use crate::registry::{PackRegistry, fingerprint};
use crate::{AppState, db};
use serde::Serialize;
use std::sync::Mutex;
use tauri::State;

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
    let next = PackRegistry::scan(&state.packs_dir);
    let changes = {
        let current = state
            .packs
            .read()
            .map_err(|_| "pack registry unavailable".to_string())?;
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
    match ops::apply_pending(pending, &state.packs_dir) {
        Ok(next) => {
            *state
                .packs
                .write()
                .map_err(|_| "pack registry unavailable".to_string())? = next;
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

#[cfg(test)]
mod tests {
    use super::*;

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
