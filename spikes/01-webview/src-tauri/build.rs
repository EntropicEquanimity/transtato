fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "open_browser",
            "forget_logins",
            "grab",
            "grab_result",
            "fill_post",
            "show_view",
            "browser_nav",
            "open_devtools",
        ])),
    )
    .expect("failed to run tauri-build");
}
