use crate::app::{self, AppState};
use crate::power;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};
use tauri::image::Image;
use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, PhysicalPosition, Rect, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tracker_core::{wall_jumped, CloseReason};

static TRAY_RUNNING: AtomicBool = AtomicBool::new(false);

pub fn install(app: &mut App) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    // Accessory / LSUIElement apps do not get a system Edit menu. Without Cut /
    // Copy / Paste / Select All in our own menu bar, Cmd+V and context-menu
    // Paste never reach the WebView settings fields (token, database IDs, people).
    let quit = PredefinedMenuItem::quit(app, Some("Quitter"))?;
    let app_menu = Submenu::with_items(app, "Notion Time Tracker", true, &[&quit])?;
    let edit = Submenu::with_items(
        app,
        "Édition",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Annuler"))?,
            &PredefinedMenuItem::redo(app, Some("Rétablir"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("Couper"))?,
            &PredefinedMenuItem::copy(app, Some("Copier"))?,
            &PredefinedMenuItem::paste(app, Some("Coller"))?,
            &PredefinedMenuItem::select_all(app, Some("Tout sélectionner"))?,
        ],
    )?;
    app.set_menu(Menu::with_items(app, &[&app_menu, &edit])?)?;

    let idle = Image::from_bytes(include_bytes!("../icons/tray-idle.png"))?;
    let mut tray = TrayIconBuilder::with_id("status")
        .tooltip("Notion Time Tracker")
        .icon(idle)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                on_tray_click(tray.app_handle(), &rect);
            }
        });
    #[cfg(target_os = "macos")]
    {
        tray = tray.icon_as_template(true);
    }
    tray.build(app)?;

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_visible_on_all_workspaces(true);
        let handle = app.handle().clone();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::Focused(false) = event {
                hide_if_idle(&handle);
            }
        });
    }

    match app.global_shortcut().on_shortcut("alt+shift+m", |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            app::toggle(&app);
            if app::needs_panel(&app) {
                show_panel(&app, None);
            }
        });
    }) {
        Ok(()) => app::set_hotkey(app.handle(), true),
        Err(_) => app::set_hotkey(app.handle(), false),
    }

    request_notifications(app.handle());
    update_tray(app.handle());
    if !current_configured(app.handle()) {
        show_panel(app.handle(), None);
    }
    spawn_loop(app.handle().clone());
    Ok(())
}

fn current_configured(app: &AppHandle) -> bool {
    app.state::<AppState>().secrets.is_set().unwrap_or(false)
        && crate::app::publish(app).configured
}

pub fn update_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("status") else {
        return;
    };
    let running = app::is_running(app);
    if TRAY_RUNNING.swap(running, Ordering::Relaxed) != running {
        let bytes: &[u8] = if running {
            include_bytes!("../icons/tray-run.png")
        } else {
            include_bytes!("../icons/tray-idle.png")
        };
        if let Ok(icon) = Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(icon));
            #[cfg(target_os = "macos")]
            let _ = tray.set_icon_as_template(true);
        }
    }
    #[cfg(target_os = "macos")]
    let _ = tray.set_title(app::running_label(app));
    let _ = tray.set_tooltip(Some(app::tray_tip(app)));
}

pub fn notify_long_run(app: &AppHandle, project: &str) {
    let name: String = project.chars().take(80).collect();
    let _ = app
        .notification()
        .builder()
        .title("Notion Time Tracker")
        .body(format!("Le minuteur tourne depuis plus de 3 h sur {name}."))
        .show();
}

pub fn request_notifications(app: &AppHandle) {
    let granted = app
        .notification()
        .request_permission()
        .ok()
        .is_some_and(|state| state == PermissionState::Granted);
    app::set_notifications(app, granted);
}

pub fn show_panel(app: &AppHandle, rect: Option<&Rect>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if let Some(rect) = rect {
        place(&window, rect);
    }
    // Regular activation makes this app key so Edit menu accelerators (Cmd+V)
    // and WebView first-responder paste work while the panel is open.
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    let _ = window.show();
    let _ = window.set_focus();
    app::mark_shown(app);
}

pub fn hide_panel(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    app::mark_hidden(app);
}

pub fn fit(app: &AppHandle, height: u32) -> Result<(), String> {
    let height = height.clamp(220, 720);
    let window = app.get_webview_window("main").ok_or("fenêtre absente")?;
    window
        .set_size(tauri::LogicalSize::new(320.0, f64::from(height)))
        .map_err(|_| "fenêtre absente".to_string())
}

fn on_tray_click(app: &AppHandle, rect: &Rect) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    let focused = window.is_focused().unwrap_or(false);
    if visible && focused {
        hide_panel(app);
        return;
    }
    if app::hidden_recently(app, 350) {
        return;
    }
    show_panel(app, Some(rect));
}

fn hide_if_idle(app: &AppHandle) {
    if app::shown_recently(app, 300) {
        return;
    }
    hide_panel(app);
}

fn place(window: &WebviewWindow, rect: &Rect) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let pos = rect.position.to_physical::<i32>(scale);
    let size = rect.size.to_physical::<u32>(scale);
    let panel_w = (320.0 * scale) as i32;
    let mut x = pos.x + size.width as i32 / 2 - panel_w / 2;
    let y = pos.y + size.height as i32;
    if let Ok(monitors) = window.available_monitors() {
        if let Some(monitor) = monitors.into_iter().find(|monitor| {
            let origin = monitor.position();
            let area = monitor.size();
            pos.x >= origin.x
                && pos.x < origin.x + area.width as i32
                && pos.y >= origin.y
                && pos.y < origin.y + area.height as i32
        }) {
            let origin = monitor.position();
            let area = monitor.size();
            let max_x = origin.x + area.width as i32 - panel_w - 8;
            x = x.clamp(origin.x + 8, max_x.max(origin.x + 8));
        }
    }
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

fn spawn_loop(app: AppHandle) {
    std::thread::spawn(move || {
        let mut prev_wall = SystemTime::now();
        let mut prev_mono = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let wall = millis(prev_wall.elapsed().unwrap_or_default());
            let mono = millis(prev_mono.elapsed());
            prev_wall = SystemTime::now();
            prev_mono = Instant::now();
            if wall_jumped(0, 0, wall, mono) {
                app::close_for(&app, CloseReason::Sleep);
                continue;
            }
            app::on_lock_edge(&app, power::screen_locked());
            app::beat(&app);
            app::maybe_refresh_projects(&app);
        }
    });
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}
