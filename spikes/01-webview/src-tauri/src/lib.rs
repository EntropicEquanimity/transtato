mod browser;
mod fill;
mod grab;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            browser::open_browser,
            browser::forget_logins,
            grab::grab,
            grab::grab_result,
            fill::fill_post
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
