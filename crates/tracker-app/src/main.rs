//! Notion Time Tracker — GPUI shell (platform services).
//!
//! Build/run (macOS, Rust beta+):
//!   cargo +beta run -p tracker-app --features gpui
//!
//! Without `gpui` / `gpui-spike`, this binary is a stub so stable Tauri CI stays green.
//! The Tauri path (`src-tauri/`, `ui/`) is untouched.

#![cfg_attr(not(all(target_os = "macos", feature = "gpui")), allow(dead_code))]

#[cfg(all(target_os = "macos", feature = "gpui"))]
mod actions;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod app_state;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod menus;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod paths;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod secrets;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod shell;
#[cfg(all(target_os = "macos", feature = "gpui"))]
mod ui;

fn main() {
    #[cfg(all(target_os = "macos", feature = "gpui"))]
    mac::run();

    #[cfg(not(all(target_os = "macos", feature = "gpui")))]
    {
        eprintln!(
            "tracker-app: enable with\n  cargo +beta run -p tracker-app --features gpui\n(macOS only; does not affect the Tauri app.)"
        );
        std::process::exit(1);
    }
}

#[cfg(all(target_os = "macos", feature = "gpui"))]
mod mac {
    use std::time::{Duration, Instant, SystemTime};

    use gpui::{App, Entity, KeyBinding};
    use gpui_platform::application;
    use tracker_core::{wall_jumped, CloseReason};

    use crate::actions::{
        CloseSettings, DismissPanel, FlushQueue, OpenNotion, PasteField, Quit, SelectProject1,
        SelectProject2, SelectProject3, SelectProject4, SelectProject5, SelectProject6,
        SelectProject7, SelectProject8, SelectProject9, ShowSettings, TogglePanel, ToggleTimer,
    };
    use crate::app_state::{self, AppState};
    use crate::menus;
    use crate::shell::{self, HotkeyEvent, TrayEvent};
    use crate::ui::{self, ShellWindows};

    pub fn run() {
        if let Some(reason) = shell::fence::conflicting_peer() {
            eprintln!("tracker-app: refuse de démarrer — {reason}");
            std::process::exit(1);
        }

        application().run(move |cx| {
            cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
            cx.set_menus(menus::app_menus());

            let mut keys = vec![
                KeyBinding::new("escape", DismissPanel, Some("Panel")),
                KeyBinding::new("escape", CloseSettings, Some("Settings")),
                KeyBinding::new("cmd-v", PasteField, Some("Panel")),
                KeyBinding::new("cmd-,", ShowSettings, None),
                KeyBinding::new("cmd-enter", ToggleTimer, Some("Panel")),
                KeyBinding::new("cmd-enter", ToggleTimer, Some("Timer")),
                KeyBinding::new("cmd-1", SelectProject1, Some("Panel")),
                KeyBinding::new("cmd-2", SelectProject2, Some("Panel")),
                KeyBinding::new("cmd-3", SelectProject3, Some("Panel")),
                KeyBinding::new("cmd-4", SelectProject4, Some("Panel")),
                KeyBinding::new("cmd-5", SelectProject5, Some("Panel")),
                KeyBinding::new("cmd-6", SelectProject6, Some("Panel")),
                KeyBinding::new("cmd-7", SelectProject7, Some("Panel")),
                KeyBinding::new("cmd-8", SelectProject8, Some("Panel")),
                KeyBinding::new("cmd-9", SelectProject9, Some("Panel")),
                KeyBinding::new("cmd-1", SelectProject1, Some("Timer")),
                KeyBinding::new("cmd-2", SelectProject2, Some("Timer")),
                KeyBinding::new("cmd-3", SelectProject3, Some("Timer")),
                KeyBinding::new("cmd-4", SelectProject4, Some("Timer")),
                KeyBinding::new("cmd-5", SelectProject5, Some("Timer")),
                KeyBinding::new("cmd-6", SelectProject6, Some("Timer")),
                KeyBinding::new("cmd-7", SelectProject7, Some("Timer")),
                KeyBinding::new("cmd-8", SelectProject8, Some("Timer")),
                KeyBinding::new("cmd-9", SelectProject9, Some("Timer")),
            ];
            keys.extend(ui::text_field_bindings());
            cx.bind_keys(keys);

            let app = AppState::install(cx);
            cx.set_global(ShellWindows::default());

            // Global actions (menu bar + hotkey path).
            {
                let app = app.clone();
                cx.on_action(move |_: &TogglePanel, cx| {
                    ui::toggle_panel(None, &app, cx);
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &ShowSettings, cx| {
                    app.update(cx, |state, cx| {
                        state.settings_open = true;
                        cx.notify();
                    });
                    if cx.global::<ShellWindows>().panel.is_none() {
                        ui::show_panel(&app, cx);
                    } else if let Some(handle) = cx.global::<ShellWindows>().panel {
                        let _ = handle.update(cx, |panel, _window, cx| {
                            panel.open_settings(cx);
                        });
                    }
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &ToggleTimer, cx| {
                    app_state::primary_action(app.clone(), cx);
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &FlushQueue, cx| {
                    app_state::spawn_flush(app.clone(), cx);
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &OpenNotion, cx| {
                    let _ = app.read(cx).open_notion();
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject1, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(0, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject2, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(1, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject3, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(2, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject4, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(3, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject5, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(4, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject6, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(5, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject7, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(6, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject8, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(7, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &SelectProject9, cx| {
                    app.update(cx, |state, cx| state.choose_project_at(8, cx));
                });
            }
            {
                let app = app.clone();
                cx.on_action(move |_: &Quit, cx| {
                    app_state::close_for(app.clone(), CloseReason::Quit, cx);
                    cx.quit();
                });
            }

            // Quit / terminate → close open task at last beat (Tauri ExitRequested parity).
            {
                let app = app.clone();
                let _quit = cx.on_app_quit(move |cx| {
                    app_state::close_for(app.clone(), CloseReason::Quit, cx);
                    async {}
                });
                // Keep subscription for process lifetime.
                std::mem::forget(_quit);
            }

            let tray_rx = shell::tray::install(cx);
            let hotkey_rx = shell::hotkey::install();
            app.update(cx, |state, _| {
                state.hotkey_on = hotkey_rx.is_some();
            });
            app.read(cx).refresh_tray();
            app_state::spawn_probe_notifications(app.clone(), cx);

            {
                let path = crate::paths::state_path();
                let configured = app.read(cx).configured();
                let flash = app.read(cx).flash.clone();
                eprintln!(
                    "tracker-app ready — state={} configured={} flash={:?} (platform services)\n\
                     dual-run: load-only launch; one-process fence; do not run Tauri alongside.",
                    path.display(),
                    configured,
                    flash
                );
                let _ = std::io::Write::flush(&mut std::io::stderr());
            }

            // Auto-open settings shell when not configured (parity with Tauri).
            if !app.read(cx).configured() {
                app.update(cx, |state, _| {
                    state.settings_open = true;
                });
            }

            spawn_tray_loop(tray_rx, app.clone(), cx);
            spawn_hotkey_loop(hotkey_rx, app.clone(), cx);
            spawn_beat_loop(app.clone(), cx);
        });
    }

    fn spawn_tray_loop(
        tray_rx: Option<std::sync::mpsc::Receiver<TrayEvent>>,
        app: Entity<AppState>,
        cx: &mut App,
    ) {
        let Some(rx) = tray_rx else {
            return;
        };
        cx.spawn(async move |cx| loop {
            match rx.try_recv() {
                Ok(TrayEvent::LeftClick { button }) => {
                    cx.update(|cx| ui::toggle_panel(Some(button), &app, cx));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        })
        .detach();
    }

    fn spawn_hotkey_loop(
        hotkey_rx: Option<std::sync::mpsc::Receiver<HotkeyEvent>>,
        app: Entity<AppState>,
        cx: &mut App,
    ) {
        let Some(rx) = hotkey_rx else {
            return;
        };
        // Tauri parity: ⌥⇧M toggles the timer, then opens the panel only when needed.
        cx.spawn(async move |cx| loop {
            match rx.try_recv() {
                Ok(HotkeyEvent::Toggle) => {
                    cx.update(|cx| {
                        let should_flush = app.update(cx, |state, cx| state.toggle_timer(cx));
                        app.read(cx).refresh_tray();
                        if should_flush {
                            app_state::spawn_flush(app.clone(), cx);
                        }
                        if app.read(cx).needs_panel() {
                            if cx.global::<ShellWindows>().panel.is_none()
                                && !cx.global::<ShellWindows>().opening
                            {
                                ui::show_panel(&app, cx);
                            }
                        }
                    });
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        })
        .detach();
    }

    fn spawn_beat_loop(app: Entity<AppState>, cx: &mut App) {
        cx.spawn(async move |cx| {
            let mut prev_wall = SystemTime::now();
            let mut prev_mono = Instant::now();
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let wall = millis(prev_wall.elapsed().unwrap_or_default());
                let mono = millis(prev_mono.elapsed());
                prev_wall = SystemTime::now();
                prev_mono = Instant::now();

                let jumped = wall_jumped(0, 0, wall, mono);
                let locked = shell::power::screen_locked();
                let _ = cx.update(|cx| {
                    if jumped {
                        app_state::close_for(app.clone(), CloseReason::Sleep, cx);
                        return;
                    }
                    app_state::on_lock_edge(app.clone(), locked, cx);
                    app_state::beat_tick(app.clone(), cx);
                    app_state::maybe_refresh_projects(app.clone(), cx);
                    let _ = app.update(cx, |state, cx| {
                        if state.tick_flash() {
                            cx.notify();
                        }
                    });
                });
            }
        })
        .detach();
    }

    fn millis(duration: Duration) -> i64 {
        i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
    }
}
