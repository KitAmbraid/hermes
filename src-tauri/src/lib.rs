mod commands;
mod db;
mod diff;
mod pack;
mod validate;
mod view;

use tauri::Manager;

pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub packs: Vec<pack::Pack>,
    pub packs_dir: std::path::PathBuf,
}

/// Temporary loader; replaced by the pack library in a later task.
fn load_packs_temp(dir: &std::path::Path) -> Vec<pack::Pack> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let mut packs: Vec<pack::Pack> = Vec::new();
    for path in files {
        if !matches!(path.extension().and_then(|e| e.to_str()), Some("yaml" | "yml")) {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("skipping pack {path:?}: {e}");
                continue;
            }
        };
        match validate::parse_pack(&text) {
            Ok(p) if packs.iter().any(|q| q.pack == p.pack) => {
                eprintln!("skipping pack {path:?}: duplicate pack id {:?}", p.pack);
            }
            Ok(p) => packs.push(p),
            Err(problems) => eprintln!("skipping pack {path:?}: {problems:?}"),
        }
    }
    packs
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
        .setup(|app| {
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
                let packs = load_packs_temp(&packs_dir);
                eprintln!("loaded {} pack(s) from {packs_dir:?}", packs.len());
                handle.manage(AppState { pool, packs, packs_dir });
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_packs,
            commands::get_packs_dir,
            commands::get_pack_variants,
            commands::create_tracker,
            commands::list_trackers,
            commands::get_tracker_view,
            commands::set_objective,
            commands::reorder_variants,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
