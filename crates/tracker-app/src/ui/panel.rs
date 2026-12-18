//! PopUp panel under the tray — timer parity + settings shell.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    div, px, App, Context, Entity, FocusHandle, Global, Subscription, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
};

use crate::actions::{CloseSettings, DismissPanel, ShowSettings};
use crate::app_state::AppState;
use crate::shell::{self, place_under_tray, primary_work_area, ScreenRect};
use crate::ui::timer::{OpenSettingsRequest, TimerView};
use crate::ui::SettingsShell;

const PANEL_W: f32 = 320.0;
const PANEL_H: f32 = 360.0;
const SETTINGS_PANEL_H: f32 = 560.0;
const CORNER: f32 = 14.0;
const FOCUS_DEBOUNCE_MS: u128 = 300;
const HIDE_DEBOUNCE_MS: u128 = 350;

#[derive(Default)]
pub struct ShellWindows {
    pub panel: Option<WindowHandle<PanelRoot>>,
    /// Set synchronously before `open_window` so a second tray/hotkey click
    /// cannot spawn another open while the first is still awaiting.
    pub opening: bool,
    /// Bumped on each show/hide so an in-flight `open_window` can detect cancel
    /// and close itself instead of becoming an orphan after hide-during-open.
    pub open_epoch: u64,
    pub last_tray: Option<ScreenRect>,
}

impl Global for ShellWindows {}

impl ShellWindows {
    fn panel_busy(&self) -> bool {
        self.panel.is_some() || self.opening
    }
}

pub struct PanelRoot {
    focus: FocusHandle,
    app: Entity<AppState>,
    timer: Entity<TimerView>,
    settings: Option<Entity<SettingsShell>>,
    _activation: Subscription,
    _settings_req: Subscription,
    _app_obs: Subscription,
    _clock: gpui::Task<()>,
}

impl PanelRoot {
    fn new(app: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let timer = cx.new(|_cx| TimerView::new(app.clone()));

        let settings_open = app.read(cx).settings_open;
        let settings = if settings_open {
            Some(cx.new(|cx| SettingsShell::new(app.clone(), window, cx)))
        } else {
            None
        };

        let app_for_obs = app.clone();
        let _activation = cx.observe_window_activation(window, move |this, window, cx| {
            if window.is_window_active() {
                return;
            }
            let shown_recently = app_for_obs.read(cx).shown_recently(FOCUS_DEBOUNCE_MS);
            if shown_recently {
                return;
            }
            this.dismiss(window, cx);
        });

        let _settings_req = cx.subscribe(&timer, |this, _timer, _: &OpenSettingsRequest, cx| {
            this.request_settings(cx);
        });

        let _app_obs = cx.observe(&app, |this, app, cx| {
            let want = app.read(cx).settings_open;
            if !want && this.settings.is_some() {
                this.settings = None;
            }
            let _ = app.update(cx, |state, _| state.tick_flash());
            cx.notify();
        });

        let app_for_clock = app.clone();
        let _clock = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let Ok(_) = this.update(cx, |_this, cx| {
                let _ = app_for_clock.update(cx, |state, cx| {
                    if state.tick_flash() {
                        cx.notify();
                    }
                });
                cx.notify();
            }) else {
                break;
            };
        });

        Self {
            focus,
            app,
            timer,
            settings,
            _activation,
            _settings_req,
            _app_obs,
            _clock,
        }
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.remove_window();
        self.app.update(cx, |state, _| state.mark_hidden());
        cx.update_global(|shell: &mut ShellWindows, _| {
            shell.open_epoch = shell.open_epoch.wrapping_add(1);
            shell.opening = false;
            shell.panel = None;
        });
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
    }

    pub fn request_settings(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |state, cx| {
            state.settings_open = true;
            cx.notify();
        });
        cx.notify();
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.request_settings(cx);
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |state, cx| {
            state.settings_open = false;
            cx.notify();
        });
        self.settings = None;
        cx.notify();
    }

    fn ensure_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let want = self.app.read(cx).settings_open;
        if want && self.settings.is_none() {
            let shell = cx.new(|cx| SettingsShell::new(self.app.clone(), window, cx));
            self.settings = Some(shell);
        } else if !want && self.settings.is_some() {
            self.settings = None;
        }
    }
}

impl Render for PanelRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_settings(window, cx);

        let body = if let Some(settings) = &self.settings {
            div()
                .id("settings-body")
                .flex()
                .flex_col()
                .size_full()
                .overflow_y_scroll()
                .child(settings.clone())
                .into_any_element()
        } else {
            div()
                .id("timer-body")
                .size_full()
                .child(self.timer.clone())
                .into_any_element()
        };

        div()
            .id("panel-root")
            .key_context("Panel")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &DismissPanel, window, cx| {
                if this.settings.is_some() {
                    this.close_settings(cx);
                } else {
                    this.dismiss(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseSettings, _window, cx| {
                this.close_settings(cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSettings, _window, cx| {
                this.request_settings(cx);
            }))
            .size_full()
            .p_4()
            .rounded(px(CORNER))
            // Tint over GPUI Blurred (contentView-level vibrancy). Alpha high
            // enough for light text; not opaque chrome.
            .bg(gpui::rgba(0x1c1c_1eb8))
            .text_color(gpui::rgb(0xf5f5f7))
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .child(body)
    }
}

pub fn toggle_panel(rect: Option<ScreenRect>, app: &Entity<AppState>, cx: &mut App) {
    if let Some(rect) = rect {
        cx.update_global(|shell: &mut ShellWindows, _| {
            shell.last_tray = Some(rect);
        });
    }

    let busy = cx.global::<ShellWindows>().panel_busy();
    let hidden_recently = app.read(cx).hidden_recently(HIDE_DEBOUNCE_MS);

    if busy {
        // Opening-in-flight counts as visible: hide cancels; do not open a second PopUp.
        hide_panel(app, cx);
        return;
    }
    if hidden_recently {
        return;
    }
    show_panel(app, cx);
}

pub fn show_panel(app: &Entity<AppState>, cx: &mut App) {
    let epoch = cx.update_global(|shell: &mut ShellWindows, _| {
        if shell.panel_busy() {
            return None;
        }
        shell.opening = true;
        shell.open_epoch = shell.open_epoch.wrapping_add(1);
        Some(shell.open_epoch)
    });
    let Some(epoch) = epoch else {
        return;
    };

    let anchor = cx
        .global::<ShellWindows>()
        .last_tray
        .unwrap_or_else(default_anchor);

    let height = if app.read(cx).settings_open {
        SETTINGS_PANEL_H
    } else {
        PANEL_H
    };
    let bounds = place_under_tray(anchor, PANEL_W, height);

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
        // Blurred = GPUI attaches NSVisualEffectView on window contentView
        // *below* the Metal sibling. Do NOT use Transparent + window-vibrancy
        // on ns_view (Metal): that overlays frost and blanks glyphs.
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };

    let app_entity = app.clone();
    let opening = cx.open_window(options, move |window, cx| {
        cx.new(|cx| PanelRoot::new(app_entity, window, cx))
    });

    app.update(cx, |state, _| state.mark_shown());

    let app_for_task = app.clone();
    cx.spawn(async move |cx| match opening.await {
        Ok(handle) => {
            cx.update(|cx| {
                let cancelled = cx.update_global(|shell: &mut ShellWindows, _| {
                    if shell.open_epoch != epoch {
                        shell.opening = false;
                        true
                    } else {
                        false
                    }
                });
                if cancelled {
                    // Hide (or a newer show) cancelled this open — drop the window.
                    let _ = handle.update(cx, |_panel, window, _cx| {
                        window.remove_window();
                    });
                    app_for_task.update(cx, |state, _| state.mark_hidden());
                    cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
                    return;
                }
                cx.update_global(|shell: &mut ShellWindows, _| {
                    shell.panel = Some(handle);
                    shell.opening = false;
                });
                let _ = handle.update(cx, |_panel, window, _cx| {
                    let kind = shell::material::apply_panel_material(window);
                    eprintln!("panel material: {kind:?}");
                });
                app_for_task.update(cx, |state, _| state.mark_shown());
            });
        }
        Err(err) => {
            eprintln!("failed to open panel: {err:#}");
            cx.update(|cx| {
                cx.update_global(|shell: &mut ShellWindows, _| {
                    if shell.open_epoch == epoch {
                        shell.panel = None;
                        shell.opening = false;
                    }
                });
                app_for_task.update(cx, |state, _| state.mark_hidden());
                cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
            });
        }
    })
    .detach();
}

pub fn hide_panel(app: &Entity<AppState>, cx: &mut App) {
    let panel = cx.update_global(|shell: &mut ShellWindows, _| {
        shell.open_epoch = shell.open_epoch.wrapping_add(1);
        shell.opening = false;
        shell.panel.take()
    });
    if let Some(handle) = panel {
        let _ = handle.update(cx, |_panel, window, _cx| {
            window.remove_window();
        });
    }
    app.update(cx, |state, _| state.mark_hidden());
    cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
}

fn default_anchor() -> ScreenRect {
    let work = primary_work_area();
    ScreenRect {
        x: work.x + work.width / 2.0 - 11.0,
        y: work.y + work.height,
        width: 22.0,
        height: 22.0,
    }
}
