mod db;
mod error;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let db = db::Db::open(&dir.join("transtato.sqlite"))?;
            let today = chrono::Local::now().date_naive();
            db.with(|conn| db::backup::daily(conn, &dir.join("backups"), today).map(|_| ()))?;
            app.manage(db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![db::get_setting, db::set_setting])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
