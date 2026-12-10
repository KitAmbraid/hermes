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
