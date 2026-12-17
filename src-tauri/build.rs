fn main() {
    let attributes = tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_state",
            "clear_token",
            "check_settings",
            "save_settings",
            "refresh_projects",
            "choose_who",
            "choose_project",
            "toggle_timer",
            "flush_queue",
            "request_notifications",
            "dismiss",
            "fit_panel",
            "open_notion",
        ]),
    );
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("tauri build failed: {error}");
    }
}
