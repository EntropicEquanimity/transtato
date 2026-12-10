mod browser;
mod db;
mod engines;
mod error;
mod grab;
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
            browser::on_startup(&dir);
            // The main webview must keep filling the window once the browser child is added.
            if let Some(w) = app.get_webview("main") {
                let _ = w.set_auto_resize(true);
            }
            app.manage(browser::BrowserState::default());
            app.manage(grab::GrabState::default());
            let db = db::Db::open(&dir.join("transtato.sqlite"))?;
            let today = chrono::Local::now().date_naive();
            db.with(|conn| db::backup::daily(conn, &dir.join("backups"), today).map(|_| ()))?;
            app.manage(db);
            app.manage(Arc::new(engines::registry::Registry::new(
                engines::registry::Registry::default_engines(),
            )));
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(
                    event,
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }
                )
            {
                browser::layout_browser(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            browser::open_url,
            browser::show_view,
            browser::browser_nav,
            browser::browser_current,
            browser::set_browser_top,
            browser::forget_logins,
            browser::open_devtools,
            grab::grab,
            grab::grab_result,
            grab::grab_next,
            grab::stop_grab,
            grab::save_grab,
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
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                browser::on_exit(app);
            }
        });
}
