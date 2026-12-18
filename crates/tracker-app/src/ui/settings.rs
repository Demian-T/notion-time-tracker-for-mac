//! Réglages + wizard step machine — frozen contracts in docs/gpui-shared-contracts.md.
//! Native TextField paste (no Édition/WebView hack). platform-services owns real notifications.

use gpui::prelude::*;
use gpui::{
    div, px, rgba, white, App, Context, ElementId, Entity, SharedString, Subscription, Window,
};
use tracker_core::{Fields, Person};

use crate::app_state::{self, AppState, CheckLine, CheckResult, SettingsDraft};
use crate::ui::text_field::{TextField, TextFieldEvent};

/// Wizard steps — same exits as shared contracts §7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    Connect,
    Bases,
    People,
    Test,
    FirstTask,
}

impl WizardStep {
    fn title(self) -> &'static str {
        match self {
            Self::Connect => "Connecter",
            Self::Bases => "Bases",
            Self::People => "Personnes",
            Self::Test => "Tester",
            Self::FirstTask => "Première tâche",
        }
    }

    fn next(self) -> Option<Self> {
        match self {
            Self::Connect => Some(Self::Bases),
            Self::Bases => Some(Self::People),
            Self::People => Some(Self::Test),
            Self::Test => Some(Self::FirstTask),
            Self::FirstTask => None,
        }
    }
}

struct PersonRow {
    name: Entity<TextField>,
    id: Entity<TextField>,
    _subs: Vec<Subscription>,
}

struct FieldRow {
    key: &'static str,
    label: SharedString,
    base: &'static str,
    input: Entity<TextField>,
    _sub: Subscription,
}

/// Full Réglages form (alias kept as SettingsShell for panel wiring).
pub struct SettingsShell {
    app: Entity<AppState>,
    wizard: Option<WizardStep>,
    token: Entity<TextField>,
    time_ds: Entity<TextField>,
    projects_ds: Entity<TextField>,
    people: Vec<PersonRow>,
    fields: Vec<FieldRow>,
    fields_open: bool,
    dirty: bool,
    checking: bool,
    check_lines: Vec<CheckLine>,
    time_error: SharedString,
    projects_error: SharedString,
    token_error: SharedString,
    people_error: SharedString,
    _field_subs: Vec<Subscription>,
}

impl SettingsShell {
    pub fn new(app: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let configured = app.read(cx).configured();
        let wizard = if configured {
            None
        } else {
            Some(WizardStep::Connect)
        };

        let token = cx.new(|cx| TextField::new("Collez le jeton interne", true, window, cx));
        let time_ds =
            cx.new(|cx| TextField::new("Identifiant ou lien de la base", false, window, cx));
        let projects_ds =
            cx.new(|cx| TextField::new("Identifiant ou lien de la base", false, window, cx));

        let mut field_subs = Vec::new();
        field_subs.push(cx.subscribe(&token, |this, _f, _: &TextFieldEvent, cx| {
            this.mark_dirty(cx);
        }));
        field_subs.push(cx.subscribe(&time_ds, |this, _f, _: &TextFieldEvent, cx| {
            this.mark_dirty(cx);
        }));
        field_subs.push(
            cx.subscribe(&projects_ds, |this, _f, _: &TextFieldEvent, cx| {
                this.mark_dirty(cx);
            }),
        );

        let field_defs: &[(&str, &str, &str)] = &[
            ("title", "Titre", "time"),
            ("project", "Projet", "time"),
            ("start", "Début", "time"),
            ("end", "Fin", "time"),
            ("member", "Personne", "time"),
            ("entryId", "Identifiant d'entrée", "time"),
            ("projectTitle", "Titre", "projects"),
            ("projectStatus", "Statut", "projects"),
            ("doneStatus", "Statut des projets terminés", "projects"),
        ];

        let mut fields = Vec::new();
        for &(key, label, base) in field_defs {
            let input = cx.new(|cx| TextField::new("", false, window, cx));
            let sub = cx.subscribe(&input, |this, _f, _: &TextFieldEvent, cx| {
                this.mark_dirty(cx);
            });
            fields.push(FieldRow {
                key,
                label: label.into(),
                base,
                input,
                _sub: sub,
            });
        }

        let mut shell = Self {
            app: app.clone(),
            wizard,
            token,
            time_ds,
            projects_ds,
            people: Vec::new(),
            fields,
            fields_open: false,
            dirty: false,
            checking: false,
            check_lines: Vec::new(),
            time_error: SharedString::default(),
            projects_error: SharedString::default(),
            token_error: SharedString::default(),
            people_error: SharedString::default(),
            _field_subs: field_subs,
        };
        shell.fill_from_config(window, cx);
        shell
    }

    fn fill_from_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let conf = self.app.read(cx).doc.config.clone();
        self.token.update(cx, |f, cx| f.clear(cx));
        self.time_ds
            .update(cx, |f, cx| f.set_content(conf.time_ds.clone(), cx));
        self.projects_ds
            .update(cx, |f, cx| f.set_content(conf.projects_ds.clone(), cx));

        let people = if conf.people.is_empty() {
            vec![Person {
                name: String::new(),
                id: String::new(),
            }]
        } else {
            conf.people.clone()
        };
        self.people.clear();
        for person in people {
            self.push_person_row(person, window, cx);
        }

        let defaults = Fields::default();
        for row in &self.fields {
            let value = match row.key {
                "title" => conf.fields.title.clone(),
                "project" => conf.fields.project.clone(),
                "start" => conf.fields.start.clone(),
                "end" => conf.fields.end.clone(),
                "member" => conf.fields.member.clone(),
                "entryId" => conf.fields.entry_id.clone(),
                "projectTitle" => conf.fields.project_title.clone(),
                "projectStatus" => conf.fields.project_status.clone(),
                "doneStatus" => conf.fields.done_status.clone(),
                _ => String::new(),
            };
            let fallback = match row.key {
                "title" => defaults.title.clone(),
                "project" => defaults.project.clone(),
                "start" => defaults.start.clone(),
                "end" => defaults.end.clone(),
                "member" => defaults.member.clone(),
                "entryId" => defaults.entry_id.clone(),
                "projectTitle" => defaults.project_title.clone(),
                "projectStatus" => defaults.project_status.clone(),
                "doneStatus" => defaults.done_status.clone(),
                _ => String::new(),
            };
            let text = if value.is_empty() { fallback } else { value };
            row.input.update(cx, |f, cx| f.set_content(text, cx));
        }
        self.dirty = false;
        self.clear_errors(cx);
        cx.notify();
    }

    fn push_person_row(&mut self, person: Person, window: &mut Window, cx: &mut Context<Self>) {
        let name = cx.new(|cx| TextField::new("Nom", false, window, cx));
        let id = cx.new(|cx| TextField::new("Identifiant utilisateur", false, window, cx));
        name.update(cx, |f, cx| f.set_content(person.name, cx));
        id.update(cx, |f, cx| f.set_content(person.id, cx));
        let mut subs = Vec::new();
        subs.push(cx.subscribe(&name, |this, _f, _: &TextFieldEvent, cx| {
            this.mark_dirty(cx);
        }));
        subs.push(cx.subscribe(&id, |this, _f, _: &TextFieldEvent, cx| {
            this.mark_dirty(cx);
        }));
        self.people.push(PersonRow {
            name,
            id,
            _subs: subs,
        });
    }

    fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    fn clear_errors(&mut self, cx: &mut Context<Self>) {
        self.time_error = SharedString::default();
        self.projects_error = SharedString::default();
        self.token_error = SharedString::default();
        self.people_error = SharedString::default();
        self.token.update(cx, |f, cx| f.set_invalid(false, cx));
        self.time_ds.update(cx, |f, cx| f.set_invalid(false, cx));
        self.projects_ds
            .update(cx, |f, cx| f.set_invalid(false, cx));
        for row in &self.fields {
            row.input.update(cx, |f, cx| f.set_invalid(false, cx));
        }
    }

    fn read_draft(&self, cx: &App) -> SettingsDraft {
        let mut fields = Fields::default();
        for row in &self.fields {
            let value = row.input.read(cx).content().trim().to_string();
            match row.key {
                "title" => fields.title = value,
                "project" => fields.project = value,
                "start" => fields.start = value,
                "end" => fields.end = value,
                "member" => fields.member = value,
                "entryId" => fields.entry_id = value,
                "projectTitle" => fields.project_title = value,
                "projectStatus" => fields.project_status = value,
                "doneStatus" => fields.done_status = value,
                _ => {}
            }
        }
        let people = self
            .people
            .iter()
            .map(|row| Person {
                name: row.name.read(cx).content().trim().to_string(),
                id: row.id.read(cx).content().trim().to_string(),
            })
            .collect();
        SettingsDraft {
            time_input: self.time_ds.read(cx).content().trim().to_string(),
            projects_input: self.projects_ds.read(cx).content().trim().to_string(),
            token: self.token.read(cx).content().to_string(),
            people,
            fields,
        }
    }

    pub fn apply_check_result(&mut self, result: CheckResult, save: bool, cx: &mut Context<Self>) {
        self.checking = false;
        self.clear_errors(cx);
        self.time_error = result.time_error.into();
        self.projects_error = result.projects_error.into();
        self.token_error = result.token_error.into();
        self.people_error = result.people_error.into();
        if !self.time_error.is_empty() {
            self.time_ds.update(cx, |f, cx| f.set_invalid(true, cx));
        }
        if !self.projects_error.is_empty() {
            self.projects_ds.update(cx, |f, cx| f.set_invalid(true, cx));
        }
        if !self.token_error.is_empty() {
            self.token.update(cx, |f, cx| f.set_invalid(true, cx));
        }
        for key in &result.invalid_fields {
            if matches!(
                key.as_str(),
                "title"
                    | "project"
                    | "start"
                    | "end"
                    | "member"
                    | "entryId"
                    | "projectTitle"
                    | "projectStatus"
                    | "doneStatus"
            ) {
                self.fields_open = true;
                if let Some(row) = self.fields.iter().find(|r| r.key == key.as_str()) {
                    row.input.update(cx, |f, cx| f.set_invalid(true, cx));
                }
            }
        }
        if result
            .lines
            .iter()
            .any(|l| !l.ok && l.text.starts_with("Champ"))
        {
            self.fields_open = true;
        }
        self.check_lines = result.lines;

        if save && result.ok {
            self.dirty = false;
            self.token.update(cx, |f, cx| f.clear(cx));
            let conf = self.app.read(cx).doc.config.clone();
            self.time_ds
                .update(cx, |f, cx| f.set_content(conf.time_ds, cx));
            self.projects_ds
                .update(cx, |f, cx| f.set_content(conf.projects_ds, cx));
            if let Some(WizardStep::Test) = self.wizard {
                self.wizard = Some(WizardStep::FirstTask);
            }
        }
        cx.notify();
    }

    fn run_check(&mut self, save: bool, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.clear_errors(cx);
        self.checking = true;
        self.check_lines = vec![CheckLine::wait("Lecture des bases dans Notion…")];
        cx.notify();

        let draft = self.read_draft(cx);
        let app = self.app.clone();
        let this = cx.entity();

        match app_state::prepare_settings_check(app.read(cx), &draft, save) {
            Err(result) => {
                self.apply_check_result(result, save, cx);
            }
            Ok((token, core_draft)) => {
                let draft_for_apply = core_draft.clone();
                cx.spawn(async move |_this, cx| {
                    let outcome = cx
                        .background_executor()
                        .spawn(async move { app_state::run_notion_check(token, &core_draft) })
                        .await;
                    let _ = cx.update(|cx| match outcome {
                        Ok(report) => {
                            let result = app.update(cx, |state, cx| {
                                let r = app_state::finish_settings_check(
                                    state,
                                    &draft_for_apply,
                                    report,
                                    save,
                                );
                                cx.notify();
                                r
                            });
                            let _ = this.update(cx, |view, cx| {
                                view.apply_check_result(result, save, cx);
                            });
                        }
                        Err(err) => {
                            let result = app_state::check_transport_error(&err);
                            let _ = this.update(cx, |view, cx| {
                                view.apply_check_result(result, save, cx);
                            });
                        }
                    });
                })
                .detach();
            }
        }
    }

    fn clear_token(&mut self, cx: &mut Context<Self>) {
        let _ = self.app.update(cx, |state, cx| state.clear_token(cx));
        self.token.update(cx, |f, cx| f.clear(cx));
        cx.notify();
    }

    fn reset_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let empty = tracker_core::Config::empty();
        // Mutate a temp config into fields defaults path via fill.
        self.app.update(cx, |state, _| {
            // Only reset the form — do not write Config until Enregistrer.
            let _ = &state.doc.config;
        });
        self.token.update(cx, |f, cx| f.clear(cx));
        self.time_ds.update(cx, |f, cx| f.clear(cx));
        self.projects_ds.update(cx, |f, cx| f.clear(cx));
        self.people.clear();
        self.push_person_row(
            Person {
                name: String::new(),
                id: String::new(),
            },
            window,
            cx,
        );
        let defaults = Fields::default();
        for row in &self.fields {
            let text = match row.key {
                "title" => defaults.title.clone(),
                "project" => defaults.project.clone(),
                "start" => defaults.start.clone(),
                "end" => defaults.end.clone(),
                "member" => defaults.member.clone(),
                "entryId" => defaults.entry_id.clone(),
                "projectTitle" => defaults.project_title.clone(),
                "projectStatus" => defaults.project_status.clone(),
                "doneStatus" => defaults.done_status.clone(),
                _ => String::new(),
            };
            row.input.update(cx, |f, cx| f.set_content(text, cx));
        }
        let _ = empty;
        self.clear_errors(cx);
        self.dirty = true;
        self.check_lines = vec![CheckLine {
            ok: true,
            warn: false,
            wait: false,
            text: "Noms de champs d'origine. Les bases et les personnes ne sont pas remplies."
                .into(),
        }];
        cx.notify();
    }

    fn add_person(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.push_person_row(
            Person {
                name: String::new(),
                id: String::new(),
            },
            window,
            cx,
        );
        self.mark_dirty(cx);
    }

    fn remove_person(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.people.len() <= 1 {
            return;
        }
        self.people.remove(index);
        self.mark_dirty(cx);
    }

    fn request_notifications(&mut self, cx: &mut Context<Self>) {
        // Real OS permission lands in platform-services.
        self.app.update(cx, |state, cx| {
            state.set_flash("Autorisation des notifications : à brancher avec platform-services.");
            cx.notify();
        });
    }

    fn wizard_continue(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.wizard else {
            return;
        };
        match step {
            WizardStep::Connect => {
                let token = self.token.read(cx).content().to_string();
                let typed = token.trim();
                if typed.is_empty() {
                    if self.app.read(cx).token_configured() {
                        self.wizard = step.next();
                        cx.notify();
                        return;
                    }
                    self.token_error = "Enregistrez le jeton d'intégration.".into();
                    self.token.update(cx, |f, cx| f.set_invalid(true, cx));
                    cx.notify();
                    return;
                }
                if !tracker_core::token_shape_ok(typed) {
                    self.token_error = "Jeton non reconnu.".into();
                    self.token.update(cx, |f, cx| f.set_invalid(true, cx));
                    cx.notify();
                    return;
                }
                if let Err(err) = self.app.read(cx).secrets.set(typed) {
                    self.token_error = err.into();
                    cx.notify();
                    return;
                }
                self.token.update(cx, |f, cx| f.clear(cx));
                self.wizard = step.next();
                cx.notify();
            }
            WizardStep::Bases | WizardStep::People => {
                // Advance after a successful check+save on Test; here just move if local ok.
                self.wizard = step.next();
                cx.notify();
            }
            WizardStep::Test => {
                self.run_check(true, cx);
            }
            WizardStep::FirstTask => {
                self.app.update(cx, |state, cx| {
                    state.settings_open = false;
                    state.set_flash("Choisissez qui / un projet, démarrez ≥ 5 s, puis arrêtez.");
                    cx.notify();
                });
            }
        }
    }

    fn close_label(&self) -> SharedString {
        if self.dirty {
            "Annuler".into()
        } else {
            "Fermer".into()
        }
    }

    fn token_hint(&self, cx: &App) -> SharedString {
        if self.app.read(cx).token_configured() {
            "Un jeton est dans le Trousseau. Laissez le champ vide pour le conserver.".into()
        } else {
            "Aucun jeton dans le Trousseau.".into()
        }
    }

    fn mac_lines(&self, cx: &App) -> Vec<CheckLine> {
        let state = self.app.read(cx);
        let nb = '\u{00a0}';
        vec![
            CheckLine {
                ok: true,
                warn: false,
                wait: false,
                text: "Icône de la barre de menus affichée.".into(),
            },
            if state.hotkey_on {
                CheckLine {
                    ok: true,
                    warn: false,
                    wait: false,
                    text: "Raccourci ⌥⇧M actif.".into(),
                }
            } else {
                CheckLine {
                    ok: false,
                    warn: true,
                    wait: false,
                    text: "Raccourci ⌥⇧M : déjà pris par une autre app.".into(),
                }
            },
            CheckLine {
                ok: true,
                warn: false,
                wait: false,
                text: "Ouverture sous l'icône active.".into(),
            },
            if state.notifications_on {
                CheckLine {
                    ok: true,
                    warn: false,
                    wait: false,
                    text: format!("Alerte 3{nb}h active."),
                }
            } else {
                CheckLine {
                    ok: false,
                    warn: true,
                    wait: false,
                    text: format!("Alerte 3{nb}h : autorisation à donner."),
                }
            },
        ]
    }
}

fn check_line_el(line: &CheckLine) -> impl IntoElement {
    let (mark, color) = if line.wait {
        ("…", rgba(0xffff_ff88))
    } else if line.ok {
        ("✓", rgba(0x34c7_59ff))
    } else if line.warn {
        ("!", rgba(0xff9f_0aff))
    } else {
        ("✕", rgba(0xff6b_6bff))
    };
    div()
        .flex()
        .gap_2()
        .items_start()
        .child(div().text_color(color).child(SharedString::from(mark)))
        .child(div().flex_1().opacity(0.9).child(line.text.clone()))
}

fn section_title(text: &str) -> impl IntoElement {
    div()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(12.))
        .opacity(0.9)
        .child(SharedString::from(text.to_string()))
}

fn hint(text: impl Into<SharedString>) -> impl IntoElement {
    div().text_size(px(11.)).opacity(0.65).child(text.into())
}

fn err_line(text: &SharedString) -> impl IntoElement {
    div()
        .text_size(px(11.))
        .text_color(rgba(0xff6b_6bff))
        .when(!text.is_empty(), |el| el.child(text.clone()))
}

fn small_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .rounded(px(8.))
        .px_3()
        .py_1()
        .text_size(px(12.))
        .bg(if primary {
            rgba(0x0a84_ffff)
        } else {
            rgba(0xffff_ff18)
        })
        .text_color(white())
        .opacity(if disabled { 0.45 } else { 1. })
        .when(!disabled, |el| el.cursor_pointer())
        .child(label.into())
}

impl Render for SettingsShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let token_configured = self.app.read(cx).token_configured();
        let notifications_on = self.app.read(cx).notifications_on;
        let title = if let Some(step) = self.wizard {
            format!("Réglages · {}", step.title())
        } else {
            "Réglages".into()
        };
        let show_full = self.wizard.is_none();
        let show_connect = show_full || matches!(self.wizard, Some(WizardStep::Connect));
        let show_bases = show_full || matches!(self.wizard, Some(WizardStep::Bases));
        let show_people = show_full || matches!(self.wizard, Some(WizardStep::People));
        let show_test = show_full
            || matches!(
                self.wizard,
                Some(WizardStep::Test) | Some(WizardStep::Connect)
            );
        let show_mac = show_full;
        let show_fields = show_full;
        let show_first = matches!(self.wizard, Some(WizardStep::FirstTask));

        let mut body = div()
            .id("settings-shell")
            .key_context("Settings")
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(14.))
                    .child(SharedString::from(title)),
            );

        if show_first {
            body = body
                .child(hint(
                    "Choisissez qui vous êtes et un projet, démarrez au moins 5 secondes, puis arrêtez. Ouvrir dans Notion doit marcher.",
                ))
                .child(
                    small_btn("wizard-first-done", "Aller au minuteur", true, false).on_click(
                        cx.listener(|this, _e, _w, cx| this.wizard_continue(cx)),
                    ),
                );
            return body;
        }

        if show_connect {
            body = body
                .child(section_title("Connexion Notion"))
                .child(hint(
                    "Un jeton d'intégration interne, limité aux deux bases. Il reste dans le Trousseau. Cette fenêtre ne le relit pas.",
                ))
                .child(hint("Jeton"))
                .child(self.token.clone())
                .child(hint(self.token_hint(cx)))
                .child(err_line(&self.token_error));
            if show_test {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(self.check_lines.iter().map(check_line_el)),
                );
            }
            body = body.child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        small_btn(
                            "test-conn",
                            if self.checking {
                                "Vérification…"
                            } else {
                                "Tester la connexion"
                            },
                            false,
                            self.checking,
                        )
                        .when(!self.checking, |el| {
                            el.on_click(cx.listener(|this, _e, _w, cx| this.run_check(false, cx)))
                        }),
                    )
                    .child(
                        small_btn(
                            "clear-token",
                            "Retirer le jeton",
                            false,
                            !token_configured || self.checking,
                        )
                        .when(token_configured && !self.checking, |el| {
                            el.on_click(cx.listener(|this, _e, _w, cx| this.clear_token(cx)))
                        }),
                    ),
            );
        }

        if show_mac {
            let mac = self.mac_lines(cx);
            body = body.child(section_title("App Mac")).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(mac.iter().map(check_line_el)),
            );
            if !notifications_on {
                body = body.child(
                    small_btn("notify-perm", "Autoriser les notifications", false, false).on_click(
                        cx.listener(|this, _e, _w, cx| {
                            this.request_notifications(cx);
                        }),
                    ),
                );
            }
        }

        if show_bases {
            body = body
                .child(section_title("Bases"))
                .child(hint("Time Tracking"))
                .child(self.time_ds.clone())
                .child(err_line(&self.time_error))
                .child(hint("Projets"))
                .child(self.projects_ds.clone())
                .child(err_line(&self.projects_error))
                .child(hint("Collez le lien de la base Notion ou son identifiant."));
        }

        if show_people {
            let can_remove = self.people.len() > 1;
            let mut people_box = div().flex().flex_col().gap_2();
            for (i, row) in self.people.iter().enumerate() {
                people_box = people_box.child(
                    div()
                        .flex()
                        .gap_1()
                        .items_center()
                        .child(div().flex_1().child(row.name.clone()))
                        .child(div().flex_1().child(row.id.clone()))
                        .child(
                            small_btn(
                                SharedString::from(format!("rm-person-{i}")),
                                "−",
                                false,
                                !can_remove,
                            )
                            .when(can_remove, |el| {
                                el.on_click(cx.listener(move |this, _e, _w, cx| {
                                    this.remove_person(i, cx);
                                }))
                            }),
                        ),
                );
            }
            body = body
                .child(section_title("Personnes"))
                .child(people_box)
                .child(err_line(&self.people_error))
                .child(
                    small_btn("add-person", "Ajouter une personne", false, false).on_click(
                        cx.listener(|this, _e, window, cx| this.add_person(window, cx)),
                    ),
                )
                .child(hint(
                    "Le nom affiché et l'identifiant de l'utilisateur Notion écrit dans le champ Personne.",
                ));
        }

        if show_fields {
            body = body.child(
                div()
                    .id("fields-toggle")
                    .cursor_pointer()
                    .opacity(0.85)
                    .child(SharedString::from(if self.fields_open {
                        "▾ Noms des champs"
                    } else {
                        "▸ Noms des champs"
                    }))
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.fields_open = !this.fields_open;
                        cx.notify();
                    })),
            );
            if self.fields_open {
                body = body.child(hint(
                    "À changer seulement si un champ est renommé dans Notion.",
                ));
                body = body.child(section_title("Time Tracking"));
                for row in self.fields.iter().filter(|r| r.base == "time") {
                    body = body.child(hint(row.label.clone())).child(row.input.clone());
                }
                body = body.child(section_title("Projets"));
                for row in self.fields.iter().filter(|r| r.base == "projects") {
                    body = body.child(hint(row.label.clone())).child(row.input.clone());
                }
            }
        }

        // Footer
        if self.wizard.is_some() {
            let cont = match self.wizard {
                Some(WizardStep::Test) => {
                    if self.checking {
                        "Vérification…"
                    } else {
                        "Enregistrer et continuer"
                    }
                }
                Some(WizardStep::Connect) => "Continuer",
                _ => "Continuer",
            };
            body = body.child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .mt_2()
                    .child(
                        small_btn("wizard-skip-full", "Réglages complets", false, false).on_click(
                            cx.listener(|this, _e, _w, cx| {
                                this.wizard = None;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(small_btn("wizard-next", cont, true, self.checking).when(
                        !self.checking,
                        |el| {
                            el.on_click(cx.listener(|this, _e, _w, cx| {
                                this.wizard_continue(cx);
                            }))
                        },
                    )),
            );
        } else {
            let save_label = if self.checking {
                "Vérification…"
            } else {
                "Enregistrer"
            };
            body =
                body.child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .mt_2()
                        .child(
                            div()
                                .id("reset-defaults")
                                .cursor_pointer()
                                .opacity(0.7)
                                .text_size(px(12.))
                                .child(SharedString::from("Valeurs d'origine"))
                                .on_click(cx.listener(|this, _e, window, cx| {
                                    this.reset_defaults(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    small_btn("close-settings", self.close_label(), false, false)
                                        .on_click(cx.listener(|this, _e, _w, cx| {
                                            this.app.update(cx, |state, cx| {
                                                state.settings_open = false;
                                                cx.notify();
                                            });
                                        })),
                                )
                                .child(
                                    small_btn("save-settings", save_label, true, self.checking)
                                        .when(!self.checking, |el| {
                                            el.on_click(cx.listener(|this, _e, _w, cx| {
                                                this.run_check(true, cx);
                                            }))
                                        }),
                                ),
                        ),
                );
        }

        let _ = window;
        body
    }
}
