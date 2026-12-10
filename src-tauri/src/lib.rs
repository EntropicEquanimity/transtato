mod db;
mod engines;
mod error;
mod io;
mod keys;
mod translate;
mod usage;

use std::sync::Arc;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let db = db::Db::open(&dir.join("transtato.sqlite"))?;
            let today = chrono::Local::now().date_naive();
            db.with(|conn| db::backup::daily(conn, &dir.join("backups"), today).map(|_| ()))?;
            app.manage(db);
            app.manage(Arc::new(engines::registry::Registry::new(
                engines::registry::Registry::default_engines(),
            )));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            db::get_setting,
            db::set_setting,
            keys::set_engine_key,
            keys::engine_has_key,
            engines::manage::test_engine,
            engines::manage::list_engines,
            engines::manage::set_engine_enabled,
            engines::manage::set_engine_order,
            engines::manage::set_engine_config,
            translate::translate,
            usage::get_usage,
            usage::set_free_limit,
            db::library::commands::list_novels,
            db::library::commands::create_novel,
            db::library::commands::list_chapters,
            db::library::commands::get_chapter,
            db::library::commands::save_raw_chapter,
            db::library::commands::save_drafts,
            db::library::commands::set_chapter_status,
            db::library::commands::next_chapter_number,
            io::import::commands::import_file,
            io::export::commands::export_chapter,
            io::export::commands::chapter_as_text,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
