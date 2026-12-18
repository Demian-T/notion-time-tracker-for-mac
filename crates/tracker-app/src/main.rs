//! Phase 0 hard-gate spike: Cap-style AppKit tray + GPUI PopUp panel.
//!
//! Build/run (macOS, Rust beta+):
//!   cargo +beta run -p tracker-app --bin tracker-app-spike --features gpui-spike
//!
//! Without `gpui-spike`, this binary is a stub so stable Tauri CI stays green.

#![cfg_attr(
    not(all(target_os = "macos", feature = "gpui-spike")),
    allow(dead_code)
)]

#[cfg(all(target_os = "macos", feature = "gpui-spike"))]
mod geometry;
#[cfg(all(target_os = "macos", feature = "gpui-spike"))]
mod hotkey;
#[cfg(all(target_os = "macos", feature = "gpui-spike"))]
mod secrets;
#[cfg(all(target_os = "macos", feature = "gpui-spike"))]
mod tray;

fn main() {
    #[cfg(all(target_os = "macos", feature = "gpui-spike"))]
    mac::run();

    #[cfg(not(all(target_os = "macos", feature = "gpui-spike")))]
    {
        eprintln!(
            "tracker-app-spike: enable with\n  cargo +beta run -p tracker-app --bin tracker-app-spike --features gpui-spike\n(macOS only; does not affect the Tauri app.)"
        );
        std::process::exit(1);
    }
}

#[cfg(all(target_os = "macos", feature = "gpui-spike"))]
mod mac {
    use std::time::{Duration, Instant};

    use gpui::prelude::*;
    use gpui::{
        actions, div, point, px, size, App, Bounds, Context, FocusHandle, Global, KeyBinding,
        KeyDownEvent, Pixels, SharedString, Subscription, Window, WindowBackgroundAppearance,
        WindowBounds, WindowHandle, WindowKind, WindowOptions,
    };
    use gpui_platform::application;

    use crate::geometry::{place_under_tray, ScreenRect};
    use crate::hotkey::{self, HotkeyEvent};
    use crate::secrets;
    use crate::tray::{self, TrayEvent};

    actions!(spike, [DismissPanel, PasteField]);

    const PANEL_W: f32 = 320.0;
    const PANEL_H: f32 = 220.0;
    const CORNER: f32 = 14.0;
    const FOCUS_DEBOUNCE_MS: u64 = 300;
    const HIDE_DEBOUNCE_MS: u64 = 350;

    struct SpikeState {
        panel: Option<WindowHandle<SpikePanel>>,
        last_tray: Option<ScreenRect>,
        shown_at: Option<Instant>,
        hidden_at: Option<Instant>,
        hotkey_ok: bool,
        keychain_note: SharedString,
    }

    impl Global for SpikeState {}

    impl SpikeState {
        fn new(keychain_note: SharedString) -> Self {
            Self {
                panel: None,
                last_tray: None,
                shown_at: None,
                hidden_at: None,
                hotkey_ok: false,
                keychain_note,
            }
        }
    }

    struct SpikePanel {
        focus: FocusHandle,
        draft: String,
        status: SharedString,
        keychain_note: SharedString,
        hotkey_ok: bool,
        _activation: Subscription,
    }

    impl SpikePanel {
        fn new(
            keychain_note: SharedString,
            hotkey_ok: bool,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) -> Self {
            let focus = cx.focus_handle();
            focus.focus(window, cx);

            let _activation = cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    return;
                }
                let shown_recently = cx
                    .global::<SpikeState>()
                    .shown_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(FOCUS_DEBOUNCE_MS));
                if shown_recently {
                    return;
                }
                this.dismiss(window, cx);
            });

            Self {
                focus,
                draft: String::new(),
                status: "Tapez ou Cmd+V — Escape ferme.".into(),
                keychain_note,
                hotkey_ok,
                _activation,
            }
        }

        fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            window.remove_window();
            cx.update_global(|state: &mut SpikeState, _| {
                state.panel = None;
                state.hidden_at = Some(Instant::now());
                state.shown_at = None;
            });
            cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
        }

        fn paste(&mut self, cx: &mut Context<Self>) {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    let n = text.chars().count();
                    self.draft.push_str(&text);
                    self.status = format!("Collé {n} caractère(s).").into();
                    cx.notify();
                }
            }
        }
    }

    impl Render for SpikePanel {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let hotkey = if self.hotkey_ok {
                "⌥⇧M enregistré"
            } else {
                "⌥⇧M non disponible"
            };

            div()
                .id("spike-panel")
                .key_context("SpikePanel")
                .track_focus(&self.focus)
                .on_action(cx.listener(|this, _: &DismissPanel, window, cx| {
                    this.dismiss(window, cx);
                }))
                .on_action(cx.listener(|this, _: &PasteField, _window, cx| {
                    this.paste(cx);
                }))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                    let keystroke = &event.keystroke;
                    if keystroke.modifiers.platform || keystroke.modifiers.control {
                        return;
                    }
                    if keystroke.key == "backspace" {
                        if !this.draft.is_empty() {
                            this.draft.pop();
                            cx.notify();
                        }
                        return;
                    }
                    if let Some(ch) = keystroke.key_char.as_deref() {
                        if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                            this.draft.push_str(ch);
                            this.status = "Saisie clavier OK.".into();
                            cx.notify();
                        }
                    }
                }))
                .size_full()
                .p_4()
                .rounded(px(CORNER))
                .bg(gpui::rgba(0x1c1c_1eaa))
                .text_color(gpui::rgb(0xf5f5f7))
                .font_family(".SystemUIFont")
                .text_size(px(13.))
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .child("GPUI Phase 0 — tray panel"),
                )
                .child(
                    div()
                        .mt_2()
                        .opacity(0.75)
                        .child("Blurred interim · 14px · path → Liquid Glass / Popover"),
                )
                .child(
                    div()
                        .mt_3()
                        .w_full()
                        .rounded(px(8.))
                        .bg(gpui::rgba(0x0000_0055))
                        .px_3()
                        .py_2()
                        .child(if self.draft.is_empty() {
                            SharedString::from("Champ texte (Cmd+V)…")
                        } else {
                            SharedString::from(self.draft.clone())
                        }),
                )
                .child(div().mt_2().opacity(0.85).child(self.status.clone()))
                .child(
                    div()
                        .mt_3()
                        .opacity(0.7)
                        .child(format!("{hotkey} · {}", self.keychain_note)),
                )
        }
    }

    pub fn run() {
        // Keychain after launch — a first-write ACL prompt must not block Accessory start.
        let keychain_note = SharedString::from("Trousseau: probe en cours…");

        application().run(move |cx| {
            cx.set_activation_policy(gpui::ActivationPolicy::Accessory);

            cx.bind_keys([
                KeyBinding::new("escape", DismissPanel, Some("SpikePanel")),
                KeyBinding::new("cmd-v", PasteField, Some("SpikePanel")),
            ]);

            cx.set_global(SpikeState::new(keychain_note));

            let tray_rx = tray::install(cx);
            let hotkey_rx = hotkey::install();
            cx.update_global(|state: &mut SpikeState, _| {
                state.hotkey_ok = hotkey_rx.is_some();
            });

            // Optional Keychain round-trip on a background thread (same service names).
            cx.spawn(async move |cx| {
                let note = cx
                    .background_executor()
                    .spawn(async { secrets::round_trip_note() })
                    .await;
                cx.update(|cx| {
                    cx.update_global(|state: &mut SpikeState, _| {
                        state.keychain_note = note;
                    });
                });
            })
            .detach();

            if let Some(rx) = tray_rx {
                cx.spawn(async move |cx| {
                    loop {
                        match rx.try_recv() {
                            Ok(TrayEvent::LeftClick { button }) => {
                                cx.update(|cx| toggle_from_tray(Some(button), cx));
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => {
                                cx.background_executor()
                                    .timer(Duration::from_millis(16))
                                    .await;
                            }
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                        }
                    }
                })
                .detach();
            }

            if let Some(rx) = hotkey_rx {
                cx.spawn(async move |cx| {
                    loop {
                        match rx.try_recv() {
                            Ok(HotkeyEvent::Toggle) => {
                                cx.update(|cx| toggle_from_tray(None, cx));
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => {
                                cx.background_executor()
                                    .timer(Duration::from_millis(16))
                                    .await;
                            }
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                        }
                    }
                })
                .detach();
            }

            eprintln!(
                "tracker-app-spike ready — click the menu-bar icon or press ⌥⇧M (Accessory, no Dock)."
            );
            let _ = std::io::Write::flush(&mut std::io::stderr());
        });
    }

    fn toggle_from_tray(rect: Option<ScreenRect>, cx: &mut App) {
        let (visible, hidden_recently) = cx.update_global(|state: &mut SpikeState, _| {
            let visible = state.panel.is_some();
            let hidden_recently = state
                .hidden_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(HIDE_DEBOUNCE_MS));
            if let Some(rect) = rect {
                state.last_tray = Some(rect);
            }
            (visible, hidden_recently)
        });

        if visible {
            hide_panel(cx);
            return;
        }
        if hidden_recently {
            return;
        }
        show_panel(cx);
    }

    fn show_panel(cx: &mut App) {
        let (anchor, keychain_note, hotkey_ok) = cx.update_global(|state: &mut SpikeState, _| {
            (
                state.last_tray.unwrap_or_else(default_anchor),
                state.keychain_note.clone(),
                state.hotkey_ok,
            )
        });

        let bounds = place_under_tray(anchor, PANEL_W, PANEL_H);

        cx.set_activation_policy(gpui::ActivationPolicy::Regular);
        cx.activate(true);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: true,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Blurred,
            ..Default::default()
        };

        let opening = cx.open_window(options, move |window, cx| {
            cx.new(|cx| SpikePanel::new(keychain_note, hotkey_ok, window, cx))
        });

        cx.update_global(|state: &mut SpikeState, _| {
            state.shown_at = Some(Instant::now());
            state.hidden_at = None;
        });

        cx.spawn(async move |cx| match opening.await {
            Ok(handle) => {
                cx.update(|cx| {
                    cx.update_global(|state: &mut SpikeState, _| {
                        state.panel = Some(handle);
                        state.shown_at = Some(Instant::now());
                    });
                });
            }
            Err(err) => {
                eprintln!("failed to open spike panel: {err:#}");
                cx.update(|cx| {
                    cx.update_global(|state: &mut SpikeState, _| {
                        state.panel = None;
                        state.shown_at = None;
                        state.hidden_at = Some(Instant::now());
                    });
                    cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
                });
            }
        })
        .detach();
    }

    fn hide_panel(cx: &mut App) {
        let panel = cx.update_global(|state: &mut SpikeState, _| state.panel.take());
        if let Some(handle) = panel {
            let _ = handle.update(cx, |_panel, window, _cx| {
                window.remove_window();
            });
        }
        cx.update_global(|state: &mut SpikeState, _| {
            state.hidden_at = Some(Instant::now());
            state.shown_at = None;
        });
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
    }

    fn default_anchor() -> ScreenRect {
        let work = crate::geometry::primary_work_area();
        ScreenRect {
            x: work.x + work.width / 2.0 - 11.0,
            y: work.y + work.height,
            width: 22.0,
            height: 22.0,
        }
    }

    #[allow(dead_code)]
    fn _keep_types(bounds: Bounds<Pixels>) {
        let _ = (point(px(0.), px(0.)), size(px(1.), px(1.)), bounds);
    }
}
