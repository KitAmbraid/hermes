mod commands;
mod db;
mod diff;
mod ops;
mod pack;
mod pack_commands;
mod registry;
mod update;
mod validate;
mod view;

use tauri::Manager;
use tauri_plugin_window_state::{StateFlags, WindowExt};

/// What the window-state plugin saves and restores. Visibility is left
/// out: the window starts hidden and `setup` always shows it.
fn window_state_flags() -> StateFlags {
    StateFlags::all() - StateFlags::VISIBLE
}

pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub packs: std::sync::RwLock<registry::PackRegistry>,
    pub packs_dir: std::path::PathBuf,
    pub pending: std::sync::Mutex<Option<ops::Pending>>,
}

/// Where packs are read from: `$HERMES_PACKS_DIR` if set, otherwise a
/// `packs` folder in the app's data directory.
fn resolve_packs_dir(data_dir: &std::path::Path) -> std::path::PathBuf {
    match std::env::var_os("HERMES_PACKS_DIR") {
        Some(dir) if !dir.is_empty() => std::path::PathBuf::from(dir),
        _ => data_dir.join("packs"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(window_state_flags())
                .skip_initial_state("main")
                .build(),
        )
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                if let Err(e) = window.restore_state(window_state_flags()) {
                    eprintln!("could not restore window state: {e}");
                }
                if let Err(e) = window.show() {
                    eprintln!("could not show window: {e}");
                }
            }
            let handle = app.handle().clone();
            tauri::async_runtime::block_on(async move {
                let data_dir = handle.path().app_data_dir().expect("no app data dir");
                std::fs::create_dir_all(&data_dir).expect("create app data dir");
                let db_path = data_dir.join("hermes.db");
                let pool = db::init_pool(db_path.to_str().expect("non-utf8 db path"))
                    .await
                    .expect("db init failed");
                let packs_dir = resolve_packs_dir(&data_dir);
                if let Err(e) = std::fs::create_dir_all(&packs_dir) {
                    eprintln!("could not create packs dir {packs_dir:?}: {e}");
                }
                let packs = registry::PackRegistry::scan(&packs_dir);
                eprintln!(
                    "loaded {} pack(s), {} failed, from {packs_dir:?}",
                    packs.loaded().count(),
                    packs.failed().count()
                );
                handle.manage(AppState {
                    pool,
                    packs: std::sync::RwLock::new(packs),
                    packs_dir,
                    pending: std::sync::Mutex::new(None),
                });
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_packs,
            commands::get_packs_dir,
            commands::get_pack_variants,
            commands::create_tracker,
            commands::list_trackers,
            commands::delete_tracker,
            commands::get_tracker_view,
            commands::set_objective,
            commands::complete_stage,
            commands::set_stage_note,
            commands::set_group_open,
            commands::reorder_variants,
            pack_commands::reload_packs,
            pack_commands::preview_add,
            pack_commands::apply_pending,
            pack_commands::cancel_pending,
            pack_commands::remove_pack,
            pack_commands::remove_failed_file,
            pack_commands::reveal_pack_file,
            pack_commands::open_packs_dir,
            pack_commands::list_pack_entries,
            update::install_kind,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
