fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "get_state",
            "clear_token",
            "store_token",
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
            "open_external",
            "nc_preset",
            "list_notion_users",
            "search_notion_bases",
        ]));
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("tauri build failed: {error}");
    }
}
