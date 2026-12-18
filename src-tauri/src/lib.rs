mod app;
mod panel;
mod power;
mod secrets;

use app::{AppState, CheckResponse, SettingsInput, View};
use tauri::AppHandle;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            app::AppState::install(app)?;
            panel::install(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            clear_token,
            store_token,
            check_settings,
            save_settings,
            refresh_projects,
            choose_who,
            choose_project,
            toggle_timer,
            flush_queue,
            request_notifications,
            dismiss,
            fit_panel,
            open_notion,
            open_external,
            nc_preset,
            list_notion_users,
            search_notion_bases
        ])
        .build(tauri::generate_context!())
        .expect("Notion Time Tracker failed to launch")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                app::close_for(app, tracker_core::CloseReason::Quit);
            }
        });
}

#[tauri::command]
fn get_state(app: AppHandle) -> View {
    app::publish(&app)
}

#[tauri::command]
fn clear_token(app: AppHandle) -> Result<View, String> {
    app::clear_token(&app)
}

#[tauri::command]
async fn store_token(app: AppHandle, token: String) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || app::store_token(&app, token))
        .await
        .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
fn nc_preset() -> tracker_core::NcPreset {
    app::nc_preset()
}

#[tauri::command]
async fn list_notion_users(app: AppHandle) -> Result<Vec<tracker_core::Person>, String> {
    tauri::async_runtime::spawn_blocking(move || app::list_notion_users(&app))
        .await
        .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
async fn search_notion_bases(
    app: AppHandle,
    query: String,
) -> Result<Vec<tracker_core::AccessibleBase>, String> {
    tauri::async_runtime::spawn_blocking(move || app::search_notion_bases(&app, query))
        .await
        .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
async fn check_settings(app: AppHandle, draft: SettingsInput) -> Result<CheckResponse, String> {
    tauri::async_runtime::spawn_blocking(move || app::check_settings(&app, draft, false))
        .await
        .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
async fn save_settings(app: AppHandle, draft: SettingsInput) -> Result<CheckResponse, String> {
    tauri::async_runtime::spawn_blocking(move || app::check_settings(&app, draft, true))
        .await
        .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
async fn refresh_projects(app: AppHandle) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app::refresh_projects(&app)?;
        Ok(app::publish(&app))
    })
    .await
    .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
fn choose_who(app: AppHandle, id: String) -> View {
    app::choose_who(&app, id)
}

#[tauri::command]
fn choose_project(app: AppHandle, id: String) -> View {
    app::choose_project(&app, id)
}

#[tauri::command]
async fn toggle_timer(app: AppHandle) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app::toggle(&app);
        Ok(app::publish(&app))
    })
    .await
    .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
async fn flush_queue(app: AppHandle) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app::flush(&app);
        Ok(app::publish(&app))
    })
    .await
    .map_err(|_| "Tâche interrompue.".to_string())?
}

#[tauri::command]
fn request_notifications(app: AppHandle) -> View {
    app::request_notifications(&app)
}

#[tauri::command]
fn dismiss(app: AppHandle) {
    panel::hide_panel(&app);
}

#[tauri::command]
fn fit_panel(app: AppHandle, height: u32) -> Result<(), String> {
    panel::fit(&app, height)
}

#[tauri::command]
fn open_notion(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = app::notion_url(&app);
    if !tracker_core::notion_https(&url) {
        return Err("Aucun lien Notion.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Ouverture impossible.".to_string())
}

#[tauri::command]
fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let trimmed = url.trim();
    if !tracker_core::notion_https(trimmed) {
        return Err("Lien non autorisé.".into());
    }
    app.opener()
        .open_url(trimmed, None::<&str>)
        .map_err(|_| "Ouverture impossible.".to_string())
}

#[allow(dead_code)]
fn _state(state: tauri::State<'_, AppState>) -> tauri::State<'_, AppState> {
    state
}
