//! AppState Entity — Document + shell flags; persists via tracker-core `Store`.

use std::time::Instant;

use gpui::{App, AppContext as _, Context, Entity, SharedString};
use tracker_core::{
    accept_toggle, clean_people, clock_hm, local_offset_seconds, notion_https, now_ms,
    token_shape_ok, tray_clock, validate_inputs, CheckReport, CloseReason, Config, Document, Draft,
    Fields, InputFault, Line, NotionClient, NotionError, Person, Project, ReqwestTransport,
    StartError, StopResult, Store,
};

use crate::paths;
use crate::secrets::{self, SecretStore};
use crate::shell;

const PROJECTS_TTL_MS: i64 = 15 * 60 * 1000;

/// Mirrors today’s Tauri `AppState` / `Inner` for the GPUI shell.
pub struct AppState {
    pub store: Store,
    pub secrets: Box<dyn SecretStore>,
    pub doc: Document,
    pub sync_error: String,
    pub sync_busy: bool,
    pub offline: bool,
    pub hotkey_on: bool,
    pub notifications_on: bool,
    pub last_toggle_ms: i64,
    pub flash: Option<String>,
    pub focus: Option<String>,
    pub hidden_at: Instant,
    pub shown_at: Instant,
    pub was_locked: bool,
    /// Settings shell open (empty placeholder until settings-parity).
    pub settings_open: bool,
    /// True while a projects refresh is in flight.
    pub projects_loading: bool,
    /// Wall-clock when the current flash should clear (UI).
    pub flash_until_ms: i64,
}

impl AppState {
    /// Load `state.json` for display only during dual-run.
    ///
    /// Do **not** call `reconcile_gap` / `Store::save` here: Tauri may still own
    /// the live session in memory, and both shells share the same
    /// `state.json` / `state.json.tmp`. Gap close + persist return when GPUI
    /// is the single writer (cutover / platform-services).
    pub fn open() -> Self {
        let store = Store::new(paths::state_path());
        let doc = match store.load() {
            Ok(doc) => doc,
            Err(_) => {
                // Read-only recovery: rename corrupt file aside, do not write a new one.
                let bad = store.path().with_extension("json.bad");
                let _ = std::fs::rename(store.path(), &bad);
                Document::empty()
            }
        };
        Self {
            store,
            secrets: secrets::open(),
            doc,
            sync_error: String::new(),
            sync_busy: false,
            offline: false,
            hotkey_on: false,
            notifications_on: false,
            last_toggle_ms: 0,
            flash: None,
            focus: None,
            hidden_at: Instant::now() - std::time::Duration::from_secs(10),
            shown_at: Instant::now() - std::time::Duration::from_secs(10),
            was_locked: false,
            settings_open: false,
            projects_loading: false,
            flash_until_ms: 0,
        }
    }

    pub fn install(cx: &mut App) -> Entity<Self> {
        cx.new(|_cx| Self::open())
    }

    /// Dual-run: do not call until GPUI is the sole writer of `state.json`.
    pub fn persist(&self) -> Result<(), String> {
        self.store
            .save(&self.doc)
            .map_err(|err| format!("Enregistrement impossible: {err:?}"))
    }

    pub fn token_configured(&self) -> bool {
        self.secrets.is_set().unwrap_or(false)
    }

    pub fn configured(&self) -> bool {
        self.token_configured() && self.doc.config.has_bases()
    }

    pub fn set_flash(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.flash_until_ms = flash_deadline(&text);
        self.flash = Some(text);
    }

    pub fn tick_flash(&mut self) -> bool {
        if self.flash.is_none() {
            return false;
        }
        if now_ms() >= self.flash_until_ms {
            self.flash = None;
            return true;
        }
        false
    }

    pub fn status_line(&self) -> (SharedString, bool) {
        if let Some(flash) = &self.flash {
            return (flash.clone().into(), false);
        }

        let n = self.doc.session.queue.len();
        if self.sync_busy {
            return ("Envoi vers Notion…".into(), false);
        }
        if n > 0 {
            let pending = pending_text(n);
            if self.offline {
                return (format!("Hors ligne, {pending}.").into(), false);
            }
            if !self.sync_error.is_empty() {
                return (
                    format!("{} {}.", self.sync_error, capitalize(&pending)).into(),
                    true,
                );
            }
            return (format!("{}.", capitalize(&pending)).into(), false);
        }

        if let Some(open) = &self.doc.session.open {
            let _ = open;
            // Running: prefer empty sync line unless we have last-sync hint.
            if self.doc.session.last.is_some() {
                return ("Synchronisé".into(), false);
            }
            return (SharedString::default(), false);
        }

        if !self.configured() {
            return (
                "Renseignez le jeton et les deux bases dans Réglages.".into(),
                false,
            );
        }
        if !self.sync_error.is_empty() {
            return (self.sync_error.clone().into(), true);
        }
        if self.doc.session.projects.is_empty() {
            return ("Chargez les projets.".into(), false);
        }
        if self.doc.session.who.is_none() {
            return ("Choisissez qui vous êtes.".into(), false);
        }
        if self.doc.session.project_id.is_none() {
            return ("Choisissez un projet.".into(), false);
        }
        if self.doc.session.last.is_some() {
            return ("Synchronisé".into(), false);
        }
        (SharedString::default(), false)
    }

    pub fn clock_text(&self) -> SharedString {
        match &self.doc.session.open {
            Some(open) => clock_hms(now_ms().saturating_sub(open.start_ms)).into(),
            None => "0:00:00".into(),
        }
    }

    pub fn primary_label(&self) -> SharedString {
        if self.doc.session.open.is_some() {
            return "Fin de tâche".into();
        }
        if !self.configured() {
            return "Ouvrir les réglages".into();
        }
        if self.doc.session.projects.is_empty() {
            if self.projects_loading {
                return "Connexion à Notion…".into();
            }
            return "Charger les projets".into();
        }
        "Début de tâche".into()
    }

    pub fn primary_disabled(&self) -> bool {
        self.projects_loading && self.doc.session.open.is_none() && self.configured()
    }

    pub fn notion_url(&self) -> Option<String> {
        if let Some(last) = &self.doc.session.last {
            if notion_https(&last.url) {
                return Some(last.url.clone());
            }
        }
        if notion_https(&self.doc.config.time_url) {
            return Some(self.doc.config.time_url.clone());
        }
        None
    }

    pub fn projects_for_ui(&self) -> Vec<Project> {
        let mut list = self.doc.session.projects.clone();
        if let Some(open) = &self.doc.session.open {
            if !list.iter().any(|p| p.id == open.project_id) {
                list.insert(
                    0,
                    Project {
                        id: open.project_id.clone(),
                        url: open.project_url.clone(),
                        name: open.project_name.clone(),
                    },
                );
            }
        }
        list
    }

    pub fn selected_who(&self) -> Option<String> {
        self.doc
            .session
            .open
            .as_ref()
            .map(|o| o.who.clone())
            .or_else(|| self.doc.session.who.clone())
    }

    pub fn selected_project_id(&self) -> Option<String> {
        self.doc
            .session
            .open
            .as_ref()
            .map(|o| o.project_id.clone())
            .or_else(|| self.doc.session.project_id.clone())
    }

    pub fn mark_shown(&mut self) {
        self.shown_at = Instant::now();
    }

    pub fn mark_hidden(&mut self) {
        self.hidden_at = Instant::now();
    }

    pub fn shown_recently(&self, within_ms: u128) -> bool {
        self.shown_at.elapsed().as_millis() < within_ms
    }

    pub fn hidden_recently(&self, within_ms: u128) -> bool {
        self.hidden_at.elapsed().as_millis() < within_ms
    }

    /// Choose who (locked while running).
    pub fn choose_who(&mut self, id: String, cx: &mut Context<Self>) {
        let people = self.doc.config.people.clone();
        if self.doc.session.choose_who(&people, &id) {
            let _ = self.persist();
            cx.notify();
        }
    }

    /// Choose project (locked while running).
    pub fn choose_project(&mut self, id: String, cx: &mut Context<Self>) {
        if self.doc.session.choose_project(&id) {
            let _ = self.persist();
            cx.notify();
        }
    }

    /// ⌘1–9 → project at index.
    pub fn choose_project_at(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.doc.session.open.is_some() {
            return;
        }
        let Some(project) = self.doc.session.projects.get(index).cloned() else {
            return;
        };
        self.choose_project(project.id, cx);
    }

    /// Start / stop with 400 ms debounce; returns whether a flush should follow.
    pub fn toggle_timer(&mut self, cx: &mut Context<Self>) -> bool {
        let now = now_ms();
        if !accept_toggle(now, self.last_toggle_ms) {
            return false;
        }
        self.last_toggle_ms = now;
        self.flash = None;
        self.focus = None;

        let mut should_flush = false;
        if self.doc.session.open.is_some() {
            let result = self.doc.session.stop(now);
            if matches!(result, StopResult::Ignored { .. }) {
                self.set_flash("Tâche de moins de 5 secondes ignorée.");
            }
            should_flush = matches!(result, StopResult::Queued { .. });
            let _ = self.persist();
        } else {
            let people = self.doc.config.people.clone();
            let id = uuid::Uuid::new_v4().to_string();
            match self.doc.session.start(&people, now, id) {
                Ok(()) => {
                    let _ = self.persist();
                }
                Err(StartError::NeedWho) => {
                    self.set_flash(StartError::NeedWho.message());
                    self.focus = Some("who".into());
                }
                Err(StartError::NeedProject) => {
                    self.set_flash(StartError::NeedProject.message());
                    self.focus = Some("project".into());
                }
                Err(StartError::AlreadyRunning) => {}
            }
        }
        cx.notify();
        should_flush
    }

    /// Open Notion URL in the default browser.
    pub fn open_notion(&self) -> Result<(), String> {
        let url = self
            .notion_url()
            .ok_or_else(|| "Aucune page Notion à ouvrir.".to_string())?;
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|err| format!("Ouverture impossible: {err}"))?;
        Ok(())
    }

    /// Clear Keychain token (does not wipe Config bases/people).
    pub fn clear_token(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        self.secrets.delete()?;
        cx.notify();
        Ok(())
    }

    /// Show panel after hotkey when not configured or start focused a field.
    pub fn needs_panel(&self) -> bool {
        !self.configured() || self.focus.is_some()
    }

    /// Close open task at last beat (sleep / lock / quit / gap).
    /// Returns whether a flush should follow (skipped for Quit, matching Tauri).
    pub fn close_for(&mut self, reason: CloseReason, cx: &mut Context<Self>) -> bool {
        let Some(note) = self.doc.session.close_at_beat(reason) else {
            return false;
        };
        self.set_flash(
            note.reason
                .message(&clock_hm(note.at_ms, local_offset_seconds())),
        );
        let queued = matches!(note.result, StopResult::Queued { .. });
        let _ = self.persist();
        cx.notify();
        queued && reason != CloseReason::Quit
    }

    /// 2 s beat: gap close, long-run alert flag, persist when beat advanced.
    /// Returns `(alert_project_name, closed)`.
    pub fn beat(&mut self, cx: &mut Context<Self>) -> (Option<String>, bool) {
        let now = now_ms();
        let beat = self.doc.session.beat(now);
        if beat.closed.is_some() {
            if let Some(note) = &beat.closed {
                self.set_flash(
                    note.reason
                        .message(&clock_hm(note.at_ms, local_offset_seconds())),
                );
            }
            let _ = self.persist();
            cx.notify();
            return (None, true);
        }
        if beat.alert {
            let name = beat.project_name;
            let _ = self.persist();
            cx.notify();
            return (Some(name), false);
        }
        if self
            .doc
            .session
            .open
            .as_ref()
            .is_some_and(|open| open.beat_ms == now)
        {
            let _ = self.persist();
        }
        (None, false)
    }

    /// Rising edge of screen lock → close with Lock reason.
    pub fn on_lock_edge(&mut self, locked: bool, cx: &mut Context<Self>) -> bool {
        let edge = locked && !self.was_locked;
        self.was_locked = locked;
        if edge {
            return self.close_for(CloseReason::Lock, cx);
        }
        false
    }

    pub fn projects_ttl_due(&self) -> bool {
        self.token_configured()
            && self.doc.config.has_bases()
            && !self.sync_busy
            && !self.projects_loading
            && now_ms().saturating_sub(self.doc.session.projects_at) > PROJECTS_TTL_MS
    }

    pub fn tray_title(&self) -> Option<String> {
        let open = self.doc.session.open.as_ref()?;
        let elapsed = now_ms().saturating_sub(open.start_ms);
        Some(tray_clock(elapsed))
    }

    pub fn tray_tip(&self) -> String {
        let hotkey = if self.hotkey_on { " ⌥⇧M." } else { "" };
        match &self.doc.session.open {
            Some(open) => format!(
                "{}, depuis {}.{}",
                open.project_name,
                clock_hm(open.start_ms, local_offset_seconds()),
                hotkey
            ),
            None => format!("Aucune tâche en cours.{hotkey}"),
        }
    }

    pub fn refresh_tray(&self) {
        shell::tray::update(
            self.doc.session.open.is_some(),
            self.tray_title().as_deref(),
            &self.tray_tip(),
        );
    }
}

/// Sleep / lock / quit close + optional flush (Tauri `close_for` path).
pub fn close_for(app: Entity<AppState>, reason: CloseReason, cx: &mut App) {
    let should_flush = app.update(cx, |state, cx| state.close_for(reason, cx));
    app.read(cx).refresh_tray();
    if should_flush {
        spawn_flush(app, cx);
    }
}

/// Beat tick from the 2 s loop.
pub fn beat_tick(app: Entity<AppState>, cx: &mut App) {
    let (alert, closed) = app.update(cx, |state, cx| state.beat(cx));
    if let Some(name) = alert {
        shell::notify::notify_long_run(&name);
    }
    app.read(cx).refresh_tray();
    if closed {
        spawn_flush(app, cx);
    }
}

/// Lock-edge probe from the 2 s loop.
pub fn on_lock_edge(app: Entity<AppState>, locked: bool, cx: &mut App) {
    let should_flush = app.update(cx, |state, cx| state.on_lock_edge(locked, cx));
    if should_flush {
        app.read(cx).refresh_tray();
        spawn_flush(app, cx);
    }
}

/// Projects TTL refresh (15 m).
pub fn maybe_refresh_projects(app: Entity<AppState>, cx: &mut App) {
    if app.read(cx).projects_ttl_due() {
        spawn_refresh_projects(app, cx);
    }
}

/// Settings / Mac-checks: request notification permission on a worker.
pub fn spawn_request_notifications(app: Entity<AppState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let granted = cx
            .background_executor()
            .spawn(async { shell::notify::request_permission() })
            .await;
        let _ = cx.update(|cx| {
            app.update(cx, |state, cx| {
                state.notifications_on = granted;
                if granted {
                    state.set_flash("Notifications autorisées.");
                } else {
                    state.set_flash("Notifications refusées ou indisponibles.");
                }
                cx.notify();
            });
        });
    })
    .detach();
}

/// Probe existing authorization at launch (no prompt).
pub fn spawn_probe_notifications(app: Entity<AppState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let granted = cx
            .background_executor()
            .spawn(async { shell::notify::authorization_granted() })
            .await;
        let _ = cx.update(|cx| {
            app.update(cx, |state, cx| {
                state.notifications_on = granted;
                cx.notify();
            });
        });
    })
    .detach();
}

/// Draft + write-only token — same shape as Tauri `SettingsInput`.
#[derive(Clone, Debug)]
pub struct SettingsDraft {
    pub time_input: String,
    pub projects_input: String,
    pub token: String,
    pub people: Vec<Person>,
    pub fields: Fields,
}

#[derive(Clone, Debug)]
pub struct CheckLine {
    pub ok: bool,
    pub warn: bool,
    pub wait: bool,
    pub text: String,
}

impl CheckLine {
    pub fn wait(text: impl Into<String>) -> Self {
        Self {
            ok: false,
            warn: false,
            wait: true,
            text: text.into(),
        }
    }

    pub fn from_core(line: &Line) -> Self {
        Self {
            ok: line.ok,
            warn: line.warn,
            wait: false,
            text: line.text.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CheckResult {
    pub ok: bool,
    pub lines: Vec<CheckLine>,
    pub time_error: String,
    pub projects_error: String,
    pub token_error: String,
    pub people_error: String,
    pub invalid_fields: Vec<String>,
}

fn check_result_from_report(report: &CheckReport) -> CheckResult {
    let people_error = report
        .lines
        .iter()
        .find(|line| !line.ok && people_line(&line.text))
        .map(|line| line.text.clone())
        .unwrap_or_default();
    CheckResult {
        ok: report.ok,
        lines: report.lines.iter().map(CheckLine::from_core).collect(),
        time_error: capitalize(&report.time_error),
        projects_error: capitalize(&report.projects_error),
        token_error: String::new(),
        people_error,
        invalid_fields: Vec::new(),
    }
}

fn people_line(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("personne") || lower.contains("identifiant")
}

fn apply_report(state: &mut AppState, draft: &Draft, report: &CheckReport) {
    let people = clean_people(&draft.people);
    state.doc.config = Config {
        time_ds: report.time_ds.clone(),
        projects_ds: report.projects_ds.clone(),
        time_url: report.time_url.clone(),
        people: people.clone(),
        fields: draft.fields.clone(),
        status_kind: report.status_kind,
    };
    if state
        .doc
        .session
        .who
        .as_ref()
        .is_some_and(|id| !people.iter().any(|person| &person.id == id))
    {
        state.doc.session.who = None;
    }
    state
        .doc
        .session
        .replace_projects(report.projects.clone(), now_ms());
    state.offline = false;
    state.sync_error.clear();
    state.set_flash("Réglages enregistrés.");
    let _ = state.persist();
}

fn fault_result(faults: &[InputFault]) -> CheckResult {
    let time_error = faults
        .iter()
        .find(|fault| fault.field == "time")
        .map(|fault| fault.message.clone())
        .unwrap_or_default();
    let projects_error = faults
        .iter()
        .find(|fault| fault.field == "projects")
        .map(|fault| fault.message.clone())
        .unwrap_or_default();
    let people = faults.iter().find(|fault| fault.field == "people");
    let mut lines = vec![CheckLine {
        ok: false,
        warn: false,
        wait: false,
        text: "Corrigez les champs signalés.".into(),
    }];
    let mut people_error = String::new();
    if let Some(person) = people {
        people_error = person.message.clone();
        lines.push(CheckLine {
            ok: false,
            warn: false,
            wait: false,
            text: person.message.clone(),
        });
    }
    let invalid_fields: Vec<String> = faults.iter().map(|f| f.field.clone()).collect();
    CheckResult {
        ok: false,
        lines,
        time_error,
        projects_error,
        token_error: String::new(),
        people_error,
        invalid_fields,
    }
}

fn message_result(text: &str, field: Option<&str>) -> CheckResult {
    let mut token_error = String::new();
    let mut time_error = String::new();
    match field {
        Some("token") => token_error = text.to_string(),
        Some("time") => time_error = text.to_string(),
        _ => {}
    }
    CheckResult {
        ok: false,
        lines: vec![CheckLine {
            ok: false,
            warn: false,
            wait: false,
            text: text.to_string(),
        }],
        time_error,
        projects_error: String::new(),
        token_error,
        people_error: String::new(),
        invalid_fields: field.map(|f| vec![f.to_string()]).unwrap_or_default(),
    }
}

/// Prepare token + draft for a background Notion check.
/// Returns `Err(CheckResult)` for validation / token faults (no network).
pub fn prepare_settings_check(
    state: &AppState,
    input: &SettingsDraft,
    save: bool,
) -> Result<(String, Draft), CheckResult> {
    let draft = Draft {
        time_input: input.time_input.clone(),
        projects_input: input.projects_input.clone(),
        people: input.people.clone(),
        fields: input.fields.clone(),
    };
    let faults = validate_inputs(&draft);
    if !faults.is_empty() {
        return Err(fault_result(&faults));
    }

    let typed = input.token.trim();
    let token = if typed.is_empty() {
        match state.secrets.get() {
            Ok(Some(value)) if token_shape_ok(&value) => value,
            Ok(_) => {
                return Err(message_result(
                    "Enregistrez le jeton d'intégration.",
                    Some("token"),
                ));
            }
            Err(err) => return Err(message_result(&err, Some("token"))),
        }
    } else if token_shape_ok(typed) {
        if save {
            if let Err(err) = state.secrets.set(typed) {
                return Err(message_result(&err, Some("token")));
            }
        }
        typed.to_string()
    } else {
        return Err(message_result("Jeton non reconnu.", Some("token")));
    };
    Ok((token, draft))
}

pub fn run_notion_check(token: String, draft: &Draft) -> Result<CheckReport, String> {
    match ReqwestTransport::new(token) {
        Ok(transport) => Ok(NotionClient::new(transport).check(draft)),
        Err(err) => Err(err.text().to_owned()),
    }
}

pub fn finish_settings_check(
    state: &mut AppState,
    draft: &Draft,
    report: CheckReport,
    save: bool,
) -> CheckResult {
    if save && report.ok {
        apply_report(state, draft, &report);
    }
    let mut result = check_result_from_report(&report);
    if save && !report.ok {
        result.lines.push(CheckLine {
            ok: false,
            warn: false,
            wait: false,
            text: "Réglages non enregistrés.".into(),
        });
    }
    result
}

pub fn check_transport_error(err: &str) -> CheckResult {
    message_result(err, None)
}

/// Spawn a projects refresh on a background thread; updates `AppState` when done.
pub fn spawn_refresh_projects(app: Entity<AppState>, cx: &mut App) {
    let busy = app.read(cx).projects_loading || app.read(cx).sync_busy;
    if busy {
        return;
    }
    let configured = app.read(cx).configured();
    if !configured {
        return;
    }

    let token = match app.read(cx).secrets.get() {
        Ok(Some(token)) if token_shape_ok(&token) => token,
        Ok(_) => {
            app.update(cx, |state, cx| {
                state.set_flash("Enregistrez le jeton d'intégration dans Réglages.");
                cx.notify();
            });
            return;
        }
        Err(err) => {
            app.update(cx, |state, cx| {
                state.set_flash(err);
                cx.notify();
            });
            return;
        }
    };
    let cfg = app.read(cx).doc.config.clone();

    app.update(cx, |state, cx| {
        state.projects_loading = true;
        state.sync_error.clear();
        cx.notify();
    });

    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move {
                match ReqwestTransport::new(token) {
                    Ok(transport) => NotionClient::new(transport).list_projects(&cfg),
                    Err(err) => Err(err),
                }
            })
            .await;

        let _ = cx.update(|cx| {
            app.update(cx, |state, cx| {
                state.projects_loading = false;
                match result {
                    Ok(projects) => {
                        state.offline = false;
                        state.sync_error.clear();
                        state.doc.session.replace_projects(projects, now_ms());
                        let _ = state.persist();
                    }
                    Err(NotionError::Offline | NotionError::RateLimited) => {
                        state.offline = true;
                        state.set_flash(NotionError::Offline.text());
                    }
                    Err(err) => {
                        state.offline = false;
                        state.sync_error = err.text().to_string();
                        state.set_flash(err.text());
                    }
                }
                cx.notify();
            });
        });
    })
    .detach();
}

/// Flush the offline queue (same semantics as Tauri `flush`).
pub fn spawn_flush(app: Entity<AppState>, cx: &mut App) {
    if app.read(cx).sync_busy || app.read(cx).doc.session.queue.is_empty() {
        return;
    }

    let token = match app.read(cx).secrets.get() {
        Ok(Some(token)) if token_shape_ok(&token) => token,
        _ => {
            app.update(cx, |state, cx| {
                state.set_flash("Enregistrez le jeton d'intégration dans Réglages.");
                cx.notify();
            });
            return;
        }
    };
    let cfg = app.read(cx).doc.config.clone();
    let queue = app.read(cx).doc.session.queue.clone();

    app.update(cx, |state, cx| {
        state.sync_busy = true;
        state.sync_error.clear();
        cx.notify();
    });

    cx.spawn(async move |cx| {
        let outcome = cx
            .background_executor()
            .spawn(async move { flush_blocking(token, cfg, queue) })
            .await;

        let _ = cx.update(|cx| {
            app.update(cx, |state, cx| {
                apply_flush_outcome(state, outcome);
                state.sync_busy = false;
                cx.notify();
            });
        });
    })
    .detach();
}

/// Primary button path: settings / refresh projects / toggle.
pub fn primary_action(app: Entity<AppState>, cx: &mut App) {
    let open = app.read(cx).doc.session.open.is_some();
    let configured = app.read(cx).configured();
    let projects_empty = app.read(cx).doc.session.projects.is_empty();

    if !configured {
        app.update(cx, |state, cx| {
            state.settings_open = true;
            cx.notify();
        });
        if let Some(handle) = cx.global::<crate::ui::ShellWindows>().panel {
            let _ = handle.update(cx, |panel, _window, cx| {
                panel.open_settings(cx);
            });
        } else {
            crate::ui::show_panel(&app, cx);
        }
        return;
    }

    if !open && projects_empty {
        spawn_refresh_projects(app, cx);
        return;
    }

    let should_flush = app.update(cx, |state, cx| state.toggle_timer(cx));
    app.read(cx).refresh_tray();
    if should_flush {
        spawn_flush(app, cx);
    }
}

enum FlushOutcome {
    Done {
        finished: Vec<(String, String)>,
        offline: bool,
        error: Option<String>,
        attempts: Vec<(String, u32)>,
    },
}

fn flush_blocking(
    token: String,
    cfg: tracker_core::Config,
    queue: Vec<tracker_core::QueueEntry>,
) -> FlushOutcome {
    let Ok(transport) = ReqwestTransport::new(token) else {
        return FlushOutcome::Done {
            finished: Vec::new(),
            offline: true,
            error: None,
            attempts: Vec::new(),
        };
    };
    let client = NotionClient::new(transport);
    let mut finished = Vec::new();
    let mut attempts = Vec::new();
    let mut offline = false;
    let mut error = None;

    for entry in queue {
        match client.push_one(&cfg, &entry, local_offset_seconds()) {
            Ok(url) => finished.push((entry.entry_id, url)),
            Err(NotionError::Offline | NotionError::RateLimited) => {
                offline = true;
                break;
            }
            Err(err) => {
                attempts.push((entry.entry_id, entry.attempts.saturating_add(1)));
                error = Some(err.text().to_string());
                break;
            }
        }
    }

    FlushOutcome::Done {
        finished,
        offline,
        error,
        attempts,
    }
}

fn apply_flush_outcome(state: &mut AppState, outcome: FlushOutcome) {
    let FlushOutcome::Done {
        finished,
        offline,
        error,
        attempts,
    } = outcome;

    for (entry_id, url) in finished {
        if state
            .doc
            .session
            .queue
            .first()
            .map(|item| item.entry_id.as_str())
            == Some(entry_id.as_str())
        {
            state.doc.session.finish_head(url);
            state.offline = false;
        }
    }
    for (entry_id, count) in attempts {
        if let Some(head) = state.doc.session.queue.first_mut() {
            if head.entry_id == entry_id {
                head.attempts = count;
            }
        }
    }
    if offline {
        state.offline = true;
        state.sync_error.clear();
    }
    if let Some(err) = error {
        state.offline = false;
        state.sync_error = err;
    }
    let _ = state.persist();
}

fn flash_deadline(text: &str) -> i64 {
    let hold = if text.starts_with("Tâche close") {
        20_000
    } else {
        6_000
    };
    now_ms() + hold
}

fn clock_hms(ms: i64) -> String {
    let t = (ms.max(0) / 1000) as u64;
    format!("{}:{:02}:{:02}", t / 3600, (t % 3600) / 60, t % 60)
}

fn pending_text(n: usize) -> String {
    if n == 1 {
        "1 entrée en attente".into()
    } else {
        format!("{n} entrées en attente")
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
