//! Timer panel — who, project, clock, start/stop, flash/status, queue, Open in Notion.

use gpui::prelude::*;
use gpui::{div, px, App, Context, Entity, SharedString, Window};

use crate::actions::{
    FlushQueue, OpenNotion, SelectProject1, SelectProject2, SelectProject3, SelectProject4,
    SelectProject5, SelectProject6, SelectProject7, SelectProject8, SelectProject9, ShowSettings,
    ToggleTimer,
};
use crate::app_state::{self, AppState};

pub struct TimerView {
    app: Entity<AppState>,
    projects_open: bool,
    who_menu_open: bool,
}

impl TimerView {
    pub fn new(app: Entity<AppState>) -> Self {
        Self {
            app,
            projects_open: false,
            who_menu_open: false,
        }
    }

    fn running(&self, cx: &App) -> bool {
        self.app.read(cx).doc.session.open.is_some()
    }

    fn toggle_projects(&mut self, cx: &mut Context<Self>) {
        if self.running(cx) {
            return;
        }
        self.projects_open = !self.projects_open;
        self.who_menu_open = false;
        cx.notify();
    }

    fn toggle_who_menu(&mut self, cx: &mut Context<Self>) {
        if self.running(cx) {
            return;
        }
        self.who_menu_open = !self.who_menu_open;
        self.projects_open = false;
        cx.notify();
    }

    fn pick_who(&mut self, id: String, cx: &mut Context<Self>) {
        self.who_menu_open = false;
        self.app.update(cx, |state, cx| state.choose_who(id, cx));
        cx.notify();
    }

    fn pick_project(&mut self, id: String, cx: &mut Context<Self>) {
        self.projects_open = false;
        self.app
            .update(cx, |state, cx| state.choose_project(id, cx));
        cx.notify();
    }

    fn pick_project_at(&mut self, index: usize, cx: &mut Context<Self>) {
        self.projects_open = false;
        self.app
            .update(cx, |state, cx| state.choose_project_at(index, cx));
        cx.notify();
    }

    fn primary(&mut self, cx: &mut Context<Self>) {
        self.projects_open = false;
        self.who_menu_open = false;
        let app = self.app.clone();
        app_state::primary_action(app, cx);
        cx.notify();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        let app = self.app.clone();
        app_state::spawn_flush(app, cx);
    }

    fn open_notion(&mut self, cx: &mut Context<Self>) {
        let _ = self.app.read(cx).open_notion();
    }

    fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |state, cx| {
            state.settings_open = true;
            cx.notify();
        });
        // PanelRoot observes settings_open and mounts the shell.
        cx.emit(OpenSettingsRequest);
    }
}

/// Timer asks the panel to show Réglages.
#[derive(Clone, Copy, Debug)]
pub struct OpenSettingsRequest;

impl gpui::EventEmitter<OpenSettingsRequest> for TimerView {}

impl Render for TimerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app.read(cx);
        let running = state.doc.session.open.is_some();
        let people = state.doc.config.people.clone();
        let selected_who = state.selected_who();
        let projects = state.projects_for_ui();
        let selected_project = state.selected_project_id();
        let clock = state.clock_text();
        let primary = state.primary_label();
        let primary_disabled = state.primary_disabled();
        let (status, status_alert) = state.status_line();
        let show_retry = !state.doc.session.queue.is_empty() && !state.sync_busy;
        let notion_enabled = state.notion_url().is_some();
        let hotkey_notice = state.configured() && !state.hotkey_on;
        let project_label = selected_project
            .as_ref()
            .and_then(|id| {
                projects
                    .iter()
                    .find(|p| &p.id == id)
                    .map(|p| p.name.clone())
            })
            .unwrap_or_else(|| {
                if projects.is_empty() {
                    "Aucun projet chargé".into()
                } else {
                    "Choisir un projet".into()
                }
            });
        let who_label = selected_who
            .as_ref()
            .and_then(|id| people.iter().find(|p| &p.id == id).map(|p| p.name.clone()))
            .unwrap_or_else(|| "Choisir".into());

        let who_row = if people.len() <= 3 {
            let mut row = div()
                .id("who-segments")
                .flex()
                .w_full()
                .rounded(px(8.))
                .bg(gpui::rgba(0x0000_0040))
                .p(px(2.))
                .gap(px(2.));
            for person in &people {
                let id = person.id.clone();
                let selected = selected_who.as_deref() == Some(person.id.as_str());
                let disabled = running;
                row = row.child(
                    div()
                        .id(SharedString::from(format!("who-{}", person.id)))
                        .flex_1()
                        .px_2()
                        .py_1()
                        .rounded(px(6.))
                        .text_size(px(12.))
                        .font_weight(if selected {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .bg(if selected {
                            gpui::rgba(0xffff_ff33)
                        } else {
                            gpui::rgba(0x0000_0000)
                        })
                        .text_color(gpui::rgb(0xf5f5f7))
                        .opacity(if disabled { 0.55 } else { 1.0 })
                        .cursor_pointer()
                        .child(person.name.clone())
                        .on_click(cx.listener(move |this, _event, _window, cx| {
                            if this.running(cx) {
                                return;
                            }
                            this.pick_who(id.clone(), cx);
                        })),
                );
            }
            row.into_any_element()
        } else {
            let mut col = div().id("who-popup").flex().flex_col().w_full().gap_1();
            col = col.child(
                div()
                    .id("who-trigger")
                    .flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .rounded(px(8.))
                    .bg(gpui::rgba(0x0000_0040))
                    .px_3()
                    .py_1()
                    .text_color(gpui::rgb(0xf5f5f7))
                    .opacity(if running { 0.55 } else { 1.0 })
                    .cursor_pointer()
                    .child(who_label)
                    .child(
                        div()
                            .text_color(gpui::rgb(0xa1a1a6))
                            .child("▾"),
                    )
                    .on_click(cx.listener(|this, _e, _w, cx| this.toggle_who_menu(cx))),
            );
            if self.who_menu_open && !running {
                let mut menu = div()
                    .id("who-menu")
                    .flex()
                    .flex_col()
                    .w_full()
                    .rounded(px(8.))
                    .bg(gpui::rgba(0x0000_0066))
                    .p_1()
                    .gap_1();
                for person in &people {
                    let id = person.id.clone();
                    let selected = selected_who.as_deref() == Some(person.id.as_str());
                    menu = menu.child(
                        div()
                            .id(SharedString::from(format!("who-opt-{}", person.id)))
                            .px_2()
                            .py_1()
                            .rounded(px(6.))
                            .bg(if selected {
                                gpui::rgba(0xffff_ff22)
                            } else {
                                gpui::rgba(0x0000_0000)
                            })
                            .cursor_pointer()
                            .child(person.name.clone())
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.pick_who(id.clone(), cx);
                            })),
                    );
                }
                col = col.child(menu);
            }
            col.into_any_element()
        };

        let mut project_block = div().id("project-block").flex().flex_col().w_full().gap_1();
        project_block = project_block.child(
            div()
                .id("project-trigger")
                .flex()
                .w_full()
                .items_center()
                .justify_between()
                .rounded(px(8.))
                .bg(gpui::rgba(0x0000_0040))
                .px_3()
                .py_1()
                .text_color(gpui::rgb(0xf5f5f7))
                .opacity(if running || projects.is_empty() {
                    0.55
                } else {
                    1.0
                })
                .cursor_pointer()
                .child(div().flex_1().child(project_label))
                .child(
                    div()
                        .text_color(gpui::rgb(0xa1a1a6))
                        .child("▾"),
                )
                .on_click(cx.listener(|this, _e, _w, cx| this.toggle_projects(cx))),
        );
        if self.projects_open && !running && !projects.is_empty() {
            let mut menu = div()
                .id("project-menu")
                .flex()
                .flex_col()
                .w_full()
                .rounded(px(8.))
                .bg(gpui::rgba(0x0000_0066))
                .p_1()
                .gap_1();
            for (index, project) in projects.iter().enumerate().take(12) {
                let id = project.id.clone();
                let selected = selected_project.as_deref() == Some(project.id.as_str());
                let shortcut = if index < 9 {
                    format!("⌘{}", index + 1)
                } else {
                    String::new()
                };
                menu = menu.child(
                    div()
                        .id(SharedString::from(format!("proj-{}", project.id)))
                        .flex()
                        .justify_between()
                        .px_2()
                        .py_1()
                        .rounded(px(6.))
                        .bg(if selected {
                            gpui::rgba(0xffff_ff22)
                        } else {
                            gpui::rgba(0x0000_0000)
                        })
                        .cursor_pointer()
                        .child(project.name.clone())
                        .child(div().opacity(0.45).text_size(px(11.)).child(shortcut))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.pick_project(id.clone(), cx);
                        })),
                );
            }
            project_block = project_block.child(menu);
        }

        let mut root = div()
            .id("timer-view")
            .key_context("Timer")
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .on_action(cx.listener(|this, _: &ToggleTimer, _w, cx| this.primary(cx)))
            .on_action(cx.listener(|this, _: &FlushQueue, _w, cx| this.retry(cx)))
            .on_action(cx.listener(|this, _: &OpenNotion, _w, cx| this.open_notion(cx)))
            .on_action(cx.listener(|this, _: &ShowSettings, _w, cx| this.open_settings(cx)))
            .on_action(cx.listener(|this, _: &SelectProject1, _w, cx| this.pick_project_at(0, cx)))
            .on_action(cx.listener(|this, _: &SelectProject2, _w, cx| this.pick_project_at(1, cx)))
            .on_action(cx.listener(|this, _: &SelectProject3, _w, cx| this.pick_project_at(2, cx)))
            .on_action(cx.listener(|this, _: &SelectProject4, _w, cx| this.pick_project_at(3, cx)))
            .on_action(cx.listener(|this, _: &SelectProject5, _w, cx| this.pick_project_at(4, cx)))
            .on_action(cx.listener(|this, _: &SelectProject6, _w, cx| this.pick_project_at(5, cx)))
            .on_action(cx.listener(|this, _: &SelectProject7, _w, cx| this.pick_project_at(6, cx)))
            .on_action(cx.listener(|this, _: &SelectProject8, _w, cx| this.pick_project_at(7, cx)))
            .on_action(cx.listener(|this, _: &SelectProject9, _w, cx| this.pick_project_at(8, cx)));

        if hotkey_notice {
            root = root.child(
                div()
                    .id("hotkey-notice")
                    .rounded(px(8.))
                    .bg(gpui::rgba(0xfcbf_3f33))
                    .px_3()
                    .py_2()
                    .text_size(px(12.))
                    .child("Le raccourci ⌥⇧M est déjà pris par une autre app."),
            );
        }

        root.child(
            div()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(15.))
                .text_color(gpui::rgb(0xf5f5f7))
                .child("Notion Time Tracker"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(gpui::rgb(0xa1a1a6))
                        .child("Qui"),
                )
                .child(who_row),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(gpui::rgb(0xa1a1a6))
                        .child("Projet"),
                )
                .child(project_block),
        )
        .child(
            div()
                .id("clock")
                .mt_1()
                .w_full()
                .flex()
                .justify_center()
                .font_family(".SystemUIFont")
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_size(px(44.))
                .text_color(if running {
                    gpui::rgb(0x4680f1)
                } else {
                    gpui::rgb(0xf5f5f7)
                })
                .child(clock),
        )
        .child(
            div()
                .id("primary")
                .mt_1()
                .w_full()
                .flex()
                .justify_center()
                .rounded(px(10.))
                .px_3()
                .py_2()
                .bg(if primary_disabled {
                    gpui::rgba(0x306c_e266)
                } else if running {
                    gpui::rgb(0x3a3a3c)
                } else {
                    gpui::rgb(0x306ce2)
                })
                .text_color(gpui::rgb(0xffffff))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .opacity(if primary_disabled { 0.7 } else { 1.0 })
                .cursor_pointer()
                .child(primary)
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    if this.app.read(cx).primary_disabled() {
                        return;
                    }
                    this.primary(cx);
                })),
        )
        .child(div().flex_1())
        .child({
            let mut foot = div()
                .id("timer-foot")
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .w_full();
            foot = foot.child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .text_color(if status_alert {
                        gpui::rgb(0xff8a80)
                    } else {
                        gpui::rgb(0xc7c7cc)
                    })
                    .child(status),
            );
            let mut acts = div().id("timer-acts").flex().items_center().gap_2();
            if show_retry {
                acts = acts.child(
                    div()
                        .id("retry")
                        .text_size(px(12.))
                        .text_color(gpui::rgb(0x96bbfd))
                        .cursor_pointer()
                        .child("Réessayer")
                        .on_click(cx.listener(|this, _e, _w, cx| this.retry(cx))),
                );
            }
            acts = acts.child(
                div()
                    .id("open-notion")
                    .text_size(px(12.))
                    .text_color(if notion_enabled {
                        gpui::rgb(0x96bbfd)
                    } else {
                        gpui::rgb(0x636366)
                    })
                    .opacity(if notion_enabled { 1.0 } else { 0.55 })
                    .cursor_pointer()
                    .child("Notion")
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if this.app.read(cx).notion_url().is_none() {
                            return;
                        }
                        this.open_notion(cx);
                    })),
            );
            acts = acts.child(
                div()
                    .id("open-settings")
                    .px_2()
                    .py_1()
                    .rounded(px(8.))
                    .bg(gpui::rgba(0xffff_ff14))
                    .cursor_pointer()
                    .child("Réglages")
                    .on_click(cx.listener(|this, _e, _w, cx| this.open_settings(cx))),
            );
            foot.child(acts)
        })
    }
}
