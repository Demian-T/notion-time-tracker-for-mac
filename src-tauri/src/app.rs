use crate::secrets::{self, SecretStore};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::{App, AppHandle, Emitter, Manager};
use tracker_core::{
    clean_people, clock_hm, local_offset_seconds, now_ms, token_shape_ok, validate_inputs,
    CheckReport, CloseReason, Config, Document, Draft, Fields, InputFault, Line, NotionClient,
    NotionError, Person, Project, QueueEntry, ReqwestTransport, Session, StartError, StatusKind,
    Store,
};

const PROJECTS_TTL_MS: i64 = 15 * 60 * 1000;

pub struct AppState {
    pub store: Store,
    pub secrets: Box<dyn SecretStore>,
    inner: Mutex<Inner>,
}

struct Inner {
    doc: Document,
    sync_error: String,
    sync_busy: bool,
    offline: bool,
    hotkey_on: bool,
    notifications_on: bool,
    last_toggle_ms: i64,
    flash: Option<String>,
    focus: Option<String>,
    pub hidden_at: Instant,
    pub shown_at: Instant,
    was_locked: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub config: Config,
    pub token_configured: bool,
    pub configured: bool,
    pub who: Option<String>,
    pub project_id: Option<String>,
    pub projects: Vec<Project>,
    pub projects_at: i64,
    pub open: Option<tracker_core::OpenTask>,
    pub queue: Vec<QueueEntry>,
    pub last: Option<tracker_core::LastEntry>,
    pub sync_busy: bool,
    pub sync_error: String,
    pub offline: bool,
    pub hotkey_on: bool,
    pub notifications_on: bool,
    pub flash: Option<String>,
    pub focus: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResponse {
    pub ok: bool,
    pub lines: Vec<WireLine>,
    pub time_error: String,
    pub projects_error: String,
    pub view: View,
}

#[derive(Serialize)]
pub struct WireLine {
    pub ok: bool,
    pub warn: bool,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    pub time_input: String,
    pub projects_input: String,
    pub token: String,
    pub people: Vec<Person>,
    pub fields: Fields,
}

impl AppState {
    pub fn install(app: &App) -> Result<(), Box<dyn std::error::Error>> {
        let dir = app.path().app_data_dir()?;
        let store = Store::new(dir.join("state.json"));
        let mut doc = match store.load() {
            Ok(doc) => doc,
            Err(_) => {
                let bad = store.path().with_extension("json.bad");
                let _ = std::fs::rename(store.path(), bad);
                Document::empty()
            }
        };
        let mut flash = None;
        if let Some(note) = doc.session.reconcile_gap(now_ms()) {
            flash = Some(
                note.reason
                    .message(&clock_hm(note.at_ms, local_offset_seconds())),
            );
            let _ = store.save(&doc);
        }
        let state = AppState {
            store,
            secrets: secrets::open(),
            inner: Mutex::new(Inner {
                doc,
                sync_error: String::new(),
                sync_busy: false,
                offline: false,
                hotkey_on: false,
                notifications_on: false,
                last_toggle_ms: 0,
                flash,
                focus: None,
                hidden_at: Instant::now() - std::time::Duration::from_secs(10),
                shown_at: Instant::now() - std::time::Duration::from_secs(10),
                was_locked: false,
            }),
        };
        app.manage(state);
        Ok(())
    }
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn publish(app: &AppHandle) -> View {
    let state = app.state::<AppState>();
    let view = current(&state);
    let _ = app.emit("state-changed", &view);
    view
}

fn current(state: &AppState) -> View {
    let token = state.secrets.is_set().unwrap_or(false);
    let inner = lock(&state.inner);
    let session = &inner.doc.session;
    let configured = token && inner.doc.config.has_bases();
    View {
        config: inner.doc.config.clone(),
        token_configured: token,
        configured,
        who: session.who.clone(),
        project_id: session.project_id.clone(),
        projects: session.projects.clone(),
        projects_at: session.projects_at,
        open: session.open.clone(),
        queue: session.queue.clone(),
        last: session.last.clone(),
        sync_busy: inner.sync_busy,
        sync_error: inner.sync_error.clone(),
        offline: inner.offline,
        hotkey_on: inner.hotkey_on,
        notifications_on: inner.notifications_on,
        flash: inner.flash.clone(),
        focus: inner.focus.clone(),
    }
}

pub fn set_hotkey(app: &AppHandle, on: bool) {
    lock(&app.state::<AppState>().inner).hotkey_on = on;
}

pub fn set_notifications(app: &AppHandle, on: bool) {
    lock(&app.state::<AppState>().inner).notifications_on = on;
}

pub fn mark_hidden(app: &AppHandle) {
    lock(&app.state::<AppState>().inner).hidden_at = Instant::now();
}

pub fn mark_shown(app: &AppHandle) {
    lock(&app.state::<AppState>().inner).shown_at = Instant::now();
}

pub fn hidden_recently(app: &AppHandle, within_ms: u128) -> bool {
    lock(&app.state::<AppState>().inner)
        .hidden_at
        .elapsed()
        .as_millis()
        < within_ms
}

pub fn shown_recently(app: &AppHandle, within_ms: u128) -> bool {
    lock(&app.state::<AppState>().inner)
        .shown_at
        .elapsed()
        .as_millis()
        < within_ms
}

pub fn needs_panel(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let view = current(&state);
    !view.configured || view.focus.is_some()
}

pub fn toggle(app: &AppHandle) {
    let state = app.state::<AppState>();
    let now = now_ms();
    let mut should_flush = false;
    {
        let mut inner = lock(&state.inner);
        if !tracker_core::accept_toggle(now, inner.last_toggle_ms) {
            return;
        }
        inner.last_toggle_ms = now;
        inner.flash = None;
        inner.focus = None;
        if inner.doc.session.open.is_some() {
            let result = inner.doc.session.stop(now);
            if matches!(result, tracker_core::StopResult::Ignored { .. }) {
                inner.flash = Some("Tâche de moins de 5 secondes ignorée.".into());
            }
            should_flush = matches!(result, tracker_core::StopResult::Queued { .. });
            let _ = state.store.save(&inner.doc);
        } else {
            let people = inner.doc.config.people.clone();
            let id = uuid::Uuid::new_v4().to_string();
            match inner.doc.session.start(&people, now, id) {
                Ok(()) => {
                    let _ = state.store.save(&inner.doc);
                }
                Err(StartError::NeedWho) => {
                    inner.flash = Some(StartError::NeedWho.message().into());
                    inner.focus = Some("who".into());
                }
                Err(StartError::NeedProject) => {
                    inner.flash = Some(StartError::NeedProject.message().into());
                    inner.focus = Some("project".into());
                }
                Err(StartError::AlreadyRunning) => {}
            }
        }
    }
    publish(app);
    crate::panel::update_tray(app);
    if should_flush {
        flush(app);
    }
}

pub fn choose_who(app: &AppHandle, id: String) -> View {
    let state = app.state::<AppState>();
    {
        let mut inner = lock(&state.inner);
        let people = inner.doc.config.people.clone();
        if inner.doc.session.choose_who(&people, &id) {
            let _ = state.store.save(&inner.doc);
        }
    }
    publish(app)
}

pub fn choose_project(app: &AppHandle, id: String) -> View {
    let state = app.state::<AppState>();
    {
        let mut inner = lock(&state.inner);
        if inner.doc.session.choose_project(&id) {
            let _ = state.store.save(&inner.doc);
        }
    }
    publish(app)
}

pub fn close_for(app: &AppHandle, reason: CloseReason) {
    let state = app.state::<AppState>();
    let mut queued = false;
    {
        let mut inner = lock(&state.inner);
        if let Some(note) = inner.doc.session.close_at_beat(reason) {
            inner.flash = Some(
                note.reason
                    .message(&clock_hm(note.at_ms, local_offset_seconds())),
            );
            queued = matches!(note.result, tracker_core::StopResult::Queued { .. });
            let _ = state.store.save(&inner.doc);
        }
    }
    publish(app);
    crate::panel::update_tray(app);
    if queued && reason != CloseReason::Quit {
        flush(app);
    }
}

pub fn beat(app: &AppHandle) {
    let state = app.state::<AppState>();
    let now = now_ms();
    let mut alert_name = None;
    let mut closed = false;
    {
        let mut inner = lock(&state.inner);
        let beat = inner.doc.session.beat(now);
        if beat.closed.is_some() {
            if let Some(note) = &beat.closed {
                inner.flash = Some(
                    note.reason
                        .message(&clock_hm(note.at_ms, local_offset_seconds())),
                );
            }
            closed = true;
            let _ = state.store.save(&inner.doc);
        } else if beat.alert {
            alert_name = Some(beat.project_name);
            let _ = state.store.save(&inner.doc);
        } else if inner
            .doc
            .session
            .open
            .as_ref()
            .is_some_and(|open| open.beat_ms == now)
        {
            let _ = state.store.save(&inner.doc);
        }
    }
    if let Some(name) = alert_name {
        crate::panel::notify_long_run(app, &name);
        publish(app);
    }
    if closed {
        publish(app);
        crate::panel::update_tray(app);
        flush(app);
    } else {
        crate::panel::update_tray(app);
    }
}

pub fn on_lock_edge(app: &AppHandle, locked: bool) {
    let state = app.state::<AppState>();
    let edge = {
        let mut inner = lock(&state.inner);
        let edge = locked && !inner.was_locked;
        inner.was_locked = locked;
        edge
    };
    if edge {
        close_for(app, CloseReason::Lock);
    }
}

pub fn maybe_refresh_projects(app: &AppHandle) {
    let state = app.state::<AppState>();
    let due = {
        let inner = lock(&state.inner);
        let token = state.secrets.is_set().unwrap_or(false);
        token
            && inner.doc.config.has_bases()
            && !inner.sync_busy
            && now_ms().saturating_sub(inner.doc.session.projects_at) > PROJECTS_TTL_MS
    };
    if due {
        let _ = refresh_projects(app);
    }
}

pub fn refresh_projects(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let cfg = lock(&state.inner).doc.config.clone();
    let projects = with_saved_token(&state, |client| client.list_projects(&cfg))?
        .map_err(|err| err.text().to_string())?;
    {
        let mut inner = lock(&state.inner);
        inner.offline = false;
        inner.sync_error.clear();
        inner.doc.session.replace_projects(projects, now_ms());
        let _ = state.store.save(&inner.doc);
    }
    publish(app);
    Ok(())
}

pub fn flush(app: &AppHandle) {
    let state = app.state::<AppState>();
    {
        let mut inner = lock(&state.inner);
        if inner.sync_busy || inner.doc.session.queue.is_empty() {
            return;
        }
        inner.sync_busy = true;
        inner.sync_error.clear();
    }
    publish(app);
    loop {
        let (entry, cfg) = {
            let inner = lock(&state.inner);
            (
                inner.doc.session.queue.first().cloned(),
                inner.doc.config.clone(),
            )
        };
        let Some(entry) = entry else { break };
        let pushed = with_saved_token(&state, |client| {
            client.push_one(&cfg, &entry, local_offset_seconds())
        });
        match pushed {
            Ok(Ok(url)) => {
                let mut inner = lock(&state.inner);
                if inner
                    .doc
                    .session
                    .queue
                    .first()
                    .map(|item| item.entry_id.as_str())
                    == Some(entry.entry_id.as_str())
                {
                    inner.doc.session.finish_head(url);
                    inner.offline = false;
                    let _ = state.store.save(&inner.doc);
                }
            }
            Ok(Err(NotionError::Offline | NotionError::RateLimited)) | Err(_) => {
                let mut inner = lock(&state.inner);
                inner.offline = true;
                inner.sync_error.clear();
                break;
            }
            Ok(Err(err)) => {
                let mut inner = lock(&state.inner);
                if let Some(head) = inner.doc.session.queue.first_mut() {
                    if head.entry_id == entry.entry_id {
                        head.attempts = head.attempts.saturating_add(1);
                    }
                }
                inner.offline = false;
                inner.sync_error = err.text().to_string();
                let _ = state.store.save(&inner.doc);
                break;
            }
        }
    }
    lock(&state.inner).sync_busy = false;
    publish(app);
    crate::panel::update_tray(app);
}

pub fn notion_url(app: &AppHandle) -> String {
    let state = app.state::<AppState>();
    let inner = lock(&state.inner);
    if let Some(last) = &inner.doc.session.last {
        if tracker_core::notion_https(&last.url) {
            return last.url.clone();
        }
    }
    if tracker_core::notion_https(&inner.doc.config.time_url) {
        return inner.doc.config.time_url.clone();
    }
    String::new()
}

pub fn clear_token(app: &AppHandle) -> Result<View, String> {
    app.state::<AppState>().secrets.delete()?;
    Ok(publish(app))
}

/// Connect wizard step: validate shape, store in Keychain, optional `/users/me` ping.
/// Does not write Config — Bases / Personnes / Tester still go through `check_settings`.
pub fn store_token(app: &AppHandle, token: String) -> Result<View, String> {
    let typed = token.trim();
    if typed.is_empty() {
        if app.state::<AppState>().secrets.is_set().unwrap_or(false) {
            return Ok(publish(app));
        }
        return Err("Collez le jeton d'intégration.".into());
    }
    if !token_shape_ok(typed) {
        return Err("Jeton non reconnu.".into());
    }
    let state = app.state::<AppState>();
    let transport =
        ReqwestTransport::new(typed.to_string()).map_err(|err| err.text().to_string())?;
    NotionClient::new(transport)
        .ping()
        .map_err(|err| err.text().to_string())?;
    state.secrets.set(typed)?;
    Ok(publish(app))
}

pub fn nc_preset() -> tracker_core::NcPreset {
    tracker_core::nc_preset()
}

pub fn list_notion_users(app: &AppHandle) -> Result<Vec<Person>, String> {
    let state = app.state::<AppState>();
    match with_saved_token(&state, |client| client.list_users())? {
        Ok(people) => Ok(people),
        Err(NotionError::Forbidden) | Err(NotionError::Unauthorized) => Ok(Vec::new()),
        Err(err) => Err(err.text().to_string()),
    }
}

pub fn search_notion_bases(
    app: &AppHandle,
    query: String,
) -> Result<Vec<tracker_core::AccessibleBase>, String> {
    let state = app.state::<AppState>();
    match with_saved_token(&state, |client| client.search_accessible_bases(&query))? {
        Ok(bases) => Ok(bases),
        Err(NotionError::Forbidden) | Err(NotionError::Unauthorized) => Ok(Vec::new()),
        Err(err) => Err(err.text().to_string()),
    }
}

pub fn request_notifications(app: &AppHandle) -> View {
    crate::panel::request_notifications(app);
    publish(app)
}

/// Test (`save=false`) or save (`save=true`) settings.
///
/// **GPUI shared contract:** same token resolution (empty → Keychain), validation,
/// `NotionClient::check`, and apply-only-when-`save && ok` semantics. Wizard steps
/// and Réglages must call this path (or an identical port), not a second Config writer.
pub fn check_settings(
    app: &AppHandle,
    input: SettingsInput,
    save: bool,
) -> Result<CheckResponse, String> {
    let draft = Draft {
        time_input: input.time_input.clone(),
        projects_input: input.projects_input.clone(),
        people: input.people.clone(),
        fields: input.fields.clone(),
    };
    let faults = validate_inputs(&draft);
    if !faults.is_empty() {
        return Ok(fault_response(app, &faults));
    }
    let state = app.state::<AppState>();
    let typed = input.token.trim();
    let token = if typed.is_empty() {
        match state.secrets.get()? {
            Some(value) if token_shape_ok(&value) => value,
            _ => {
                return Ok(message_response(
                    app,
                    "Enregistrez le jeton d'intégration.",
                    "cfg-token",
                ));
            }
        }
    } else if token_shape_ok(typed) {
        if save {
            state.secrets.set(typed)?;
        }
        typed.to_string()
    } else {
        return Ok(message_response(app, "Jeton non reconnu.", "cfg-token"));
    };
    let report = match ReqwestTransport::new(token) {
        Ok(transport) => NotionClient::new(transport).check(&draft),
        Err(err) => {
            return Ok(message_response(app, err.text(), ""));
        }
    };
    if save && report.ok {
        apply_report(&state, &draft, &report);
    }
    let response = CheckResponse {
        ok: report.ok,
        time_error: capitalize(&report.time_error),
        projects_error: capitalize(&report.projects_error),
        lines: report.lines.iter().map(wire).collect(),
        view: publish(app),
    };
    Ok(response)
}

fn apply_report(state: &AppState, draft: &Draft, report: &CheckReport) {
    let mut inner = lock(&state.inner);
    let people = clean_people(&draft.people);
    inner.doc.config = Config {
        time_ds: report.time_ds.clone(),
        projects_ds: report.projects_ds.clone(),
        time_url: report.time_url.clone(),
        people: people.clone(),
        fields: draft.fields.clone(),
        status_kind: report.status_kind,
    };
    if inner
        .doc
        .session
        .who
        .as_ref()
        .is_some_and(|id| !people.iter().any(|person| &person.id == id))
    {
        inner.doc.session.who = None;
    }
    inner
        .doc
        .session
        .replace_projects(report.projects.clone(), now_ms());
    inner.offline = false;
    inner.sync_error.clear();
    inner.flash = Some("Réglages enregistrés.".into());
    let _ = state.store.save(&inner.doc);
}

fn fault_response(app: &AppHandle, faults: &[InputFault]) -> CheckResponse {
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
    let mut lines = vec![WireLine {
        ok: false,
        warn: false,
        text: "Corrigez les champs signalés.".into(),
    }];
    if let Some(person) = people {
        lines.push(WireLine {
            ok: false,
            warn: false,
            text: person.message.clone(),
        });
    }
    CheckResponse {
        ok: false,
        lines,
        time_error,
        projects_error,
        view: publish(app),
    }
}

fn message_response(app: &AppHandle, text: &str, _field: &str) -> CheckResponse {
    CheckResponse {
        ok: false,
        lines: vec![WireLine {
            ok: false,
            warn: false,
            text: text.to_string(),
        }],
        time_error: if _field == "cfg-token" {
            String::new()
        } else {
            text.to_string()
        },
        projects_error: String::new(),
        view: publish(app),
    }
}

fn wire(line: &Line) -> WireLine {
    WireLine {
        ok: line.ok,
        warn: line.warn,
        text: line.text.clone(),
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn with_saved_token<T>(
    state: &AppState,
    run: impl FnOnce(&NotionClient<ReqwestTransport>) -> Result<T, NotionError>,
) -> Result<Result<T, NotionError>, String> {
    let Some(token) = state.secrets.get()? else {
        return Err("Enregistrez le jeton d'intégration dans Réglages.".into());
    };
    if !token_shape_ok(&token) {
        return Err("Jeton non reconnu.".into());
    }
    let transport = ReqwestTransport::new(token).map_err(|err| err.text().to_string())?;
    Ok(run(&NotionClient::new(transport)))
}

#[cfg(target_os = "macos")]
pub fn running_label(app: &AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let inner = lock(&state.inner);
    let open = inner.doc.session.open.as_ref()?;
    let elapsed = now_ms().saturating_sub(open.start_ms);
    Some(tracker_core::tray_clock(elapsed))
}

pub fn tray_tip(app: &AppHandle) -> String {
    let state = app.state::<AppState>();
    let inner = lock(&state.inner);
    let hotkey = if inner.hotkey_on { " ⌥⇧M." } else { "" };
    match &inner.doc.session.open {
        Some(open) => format!(
            "{}, depuis {}.{}",
            open.project_name,
            clock_hm(open.start_ms, local_offset_seconds()),
            hotkey
        ),
        None => format!("Aucune tâche en cours.{hotkey}"),
    }
}

pub fn is_running(app: &AppHandle) -> bool {
    lock(&app.state::<AppState>().inner)
        .doc
        .session
        .open
        .is_some()
}

#[allow(dead_code)]
fn _status_kind(kind: StatusKind) -> StatusKind {
    kind
}

#[allow(dead_code)]
fn _session(session: Session) -> Session {
    session
}
