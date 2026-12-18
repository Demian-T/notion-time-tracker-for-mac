//! Notion Time Tracker — GPUI shell (Phase 3 settings parity).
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
    use std::time::Duration;

    use gpui::{App, Entity, KeyBinding};
    use gpui_platform::application;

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
            cx.on_action(|_: &Quit, cx| {
                cx.quit();
            });

            let tray_rx = shell::tray::install(cx);
            let hotkey_rx = shell::hotkey::install();
            app.update(cx, |state, _| {
                state.hotkey_on = hotkey_rx.is_some();
            });

            {
                let path = crate::paths::state_path();
                let configured = app.read(cx).configured();
                let flash = app.read(cx).flash.clone();
                eprintln!(
                    "tracker-app ready — state={} configured={} flash={:?} (timer parity)\n\
                     dual-run: do not run the Tauri app at the same time (shared state.json + ⌥⇧M).",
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
        cx.spawn(async move |cx| loop {
            match rx.try_recv() {
                Ok(HotkeyEvent::Toggle) => {
                    cx.update(|cx| ui::toggle_panel(None, &app, cx));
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
}
