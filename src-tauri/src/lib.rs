#[cfg(any(test, feature = "bench"))]
pub mod bench;
mod browser;
mod db;
mod engines;
mod error;
mod glossary;
mod grab;
mod io;
mod keys;
mod narration;
mod translate;
mod updater;
mod usage;
mod wordpress;

use std::sync::Arc;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // No automatic link handling: it is injected into every webview, and in browser tabs it
        // swallowed left-clicks on target=_blank links (JJWXC, Qidian). The UI opens external
        // links itself through openExternal.
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            browser::on_startup(&dir);
            // The main webview must keep filling the window once the browser child is added.
            if let Some(w) = app.get_webview("main") {
                let _ = w.set_auto_resize(true);
            }
            app.manage(browser::BrowserState::default());
            app.manage(browser::tabs::TabsState::default());
            app.manage(browser::toast::ToastState::default());
            app.manage(grab::GrabState::default());
            app.manage(wordpress::WpState::default());
            // After a Go back, swap in the pre-update backup before the database is opened.
            let _ = updater::restore_on_launch(&dir, db::migrations::SCHEMA_VERSION);
            let db = db::Db::open(&dir.join("transtato.sqlite"))?;
            let today = chrono::Local::now().date_naive();
            db.with(|conn| db::backup::daily(conn, &dir.join("backups"), today).map(|_| ()))?;
            app.manage(db);
            browser::tabs::restore(app.handle());
            updater::spawn_background(app.handle().clone());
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
            browser::tabs::tab_list,
            browser::tabs::tab_new,
            browser::tabs::tab_close,
            browser::tabs::tab_activate,
            browser::tabs::tab_move,
            browser::tabs::tab_reopen_closed,
            browser::toast::toast_show,
            browser::toast::toast_hide,
            browser::toast::toast_current,
            browser::toast::toast_resize,
            browser::toast::toast_action,
            grab::grab,
            grab::grab_result,
            grab::grab_next,
            grab::stop_grab,
            grab::save_grab,
            grab::save_grab_summary,
            narration::narration_status,
            narration::narration_download,
            narration::narration_remove,
            narration::narrate,
            wordpress::wp_create_post,
            wordpress::wp_fill_result,
            db::get_setting,
            db::set_setting,
            keys::set_engine_key,
            engines::manage::test_engine,
            engines::manage::list_engines,
            engines::manage::set_engine_enabled,
            engines::manage::set_engine_order,
            engines::manage::set_engine_config,
            translate::translate,
            glossary::get_glossary,
            glossary::add_glossary_term,
            glossary::update_glossary_term,
            glossary::delete_glossary_term,
            glossary::import_glossary_text,
            glossary::import_glossary_file,
            glossary::export_glossary_file,
            glossary::set_term_swap,
            glossary::move_glossary_term,
            glossary::delete_glossary_terms,
            glossary::update_glossary_terms,
            glossary::move_glossary_terms,
            glossary::guess_term_source,
            usage::get_usage,
            updater::check_update,
            updater::install_update,
            updater::go_back,
            db::bookmarks::commands::list_bookmarks,
            db::bookmarks::commands::add_bookmark,
            db::bookmarks::commands::rename_bookmark,
            db::bookmarks::commands::delete_bookmark,
            db::bookmarks::commands::move_bookmark,
            db::bookmarks::commands::make_folder_from_drop,
            db::library::commands::list_novels,
            db::library::commands::get_novel,
            db::library::commands::create_novel,
            db::library::commands::list_chapters,
            db::library::commands::get_chapter,
            db::library::commands::save_raw_chapter_split,
            db::library::commands::save_summary,
            db::library::commands::get_summary,
            db::library::commands::update_novel,
            db::library::commands::delete_novel,
            db::library::commands::delete_chapter,
            db::library::commands::update_chapter_meta,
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
