//! Domain model for Notion Time Tracker.
//!
//! **GPUI shared contracts (frozen):** `Config`, `Fields`, `Person`, `Draft`,
//! `Document` / `DOC_VERSION`, `has_bases`, `token_shape_ok`, and the validation
//! messages below are the settings/onboarding contract. Shell rewrites (Tauri →
//! GPUI) must keep field names, JSON camelCase keys, and configured semantics
//! so Keychain + `state.json` migrate. Do not redesign these types for UI chrome.

use chrono::{DateTime, Datelike, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MIN_TASK_MS: i64 = 5_000;
pub const BEAT_MS: i64 = 15_000;
pub const GAP_MS: i64 = 5 * 60 * 1000;
pub const LONG_RUN_MS: i64 = 3 * 60 * 60 * 1000;
pub const TOGGLE_GAP_MS: i64 = 400;
/// Persisted document schema version — bump only with an explicit migration.
pub const DOC_VERSION: u32 = 1;

/// Display name + Notion user UUID for the Team Member people field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub name: String,
    pub id: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusKind {
    #[default]
    Status,
    Select,
}

/// Notion property name overrides. Defaults match the NC Time Tracking / Projects schema.
/// Frozen for GPUI settings-parity — change only with intentional migration + contract doc update.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fields {
    pub title: String,
    pub project: String,
    pub start: String,
    pub end: String,
    pub member: String,
    pub entry_id: String,
    pub project_title: String,
    pub project_status: String,
    pub done_status: String,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            title: "Name".into(),
            project: "Projects".into(),
            start: "Start Time".into(),
            end: "End Time".into(),
            member: "Team Member".into(),
            entry_id: "Entry ID".into(),
            project_title: "Name".into(),
            project_status: "Status".into(),
            done_status: "Complete".into(),
        }
    }
}

impl Fields {
    pub fn named(&self) -> [(&str, &str); 9] {
        [
            ("title", self.title.as_str()),
            ("project", self.project.as_str()),
            ("start", self.start.as_str()),
            ("end", self.end.as_str()),
            ("member", self.member.as_str()),
            ("entryId", self.entry_id.as_str()),
            ("projectTitle", self.project_title.as_str()),
            ("projectStatus", self.project_status.as_str()),
            ("doneStatus", self.done_status.as_str()),
        ]
    }
}

/// Saved Notion bases + people. Token lives in Keychain, never here.
/// `configured` in the shell := Keychain token set ∧ [`Self::has_bases`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub time_ds: String,
    pub projects_ds: String,
    pub time_url: String,
    pub people: Vec<Person>,
    pub fields: Fields,
    pub status_kind: StatusKind,
}

impl Config {
    pub fn empty() -> Self {
        Self {
            time_ds: String::new(),
            projects_ds: String::new(),
            time_url: String::new(),
            people: Vec::new(),
            fields: Fields::default(),
            status_kind: StatusKind::Status,
        }
    }

    /// Bases + at least one person. Does not include Keychain token state.
    pub fn has_bases(&self) -> bool {
        !self.time_ds.is_empty() && !self.projects_ds.is_empty() && !self.people.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub url: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenTask {
    pub entry_id: String,
    pub project_id: String,
    pub project_name: String,
    pub project_url: String,
    pub who: String,
    pub start_ms: i64,
    pub beat_ms: i64,
    pub alerted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueEntry {
    pub entry_id: String,
    pub project_id: String,
    pub project_name: String,
    pub project_url: String,
    pub who: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub attempts: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LastEntry {
    pub name: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Session {
    pub who: Option<String>,
    pub project_id: Option<String>,
    pub projects: Vec<Project>,
    pub projects_at: i64,
    pub open: Option<OpenTask>,
    pub queue: Vec<QueueEntry>,
    pub last: Option<LastEntry>,
}

impl Session {
    pub fn empty() -> Self {
        Self {
            who: None,
            project_id: None,
            projects: Vec::new(),
            projects_at: 0,
            open: None,
            queue: Vec::new(),
            last: None,
        }
    }

    pub fn choose_who(&mut self, people: &[Person], id: &str) -> bool {
        if self.open.is_some() || !people.iter().any(|p| p.id == id) {
            return false;
        }
        self.who = Some(id.to_string());
        true
    }

    pub fn choose_project(&mut self, id: &str) -> bool {
        if self.open.is_some() {
            return false;
        }
        if id.is_empty() {
            self.project_id = None;
            return true;
        }
        if !self.projects.iter().any(|p| p.id == id) {
            return false;
        }
        self.project_id = Some(id.to_string());
        true
    }

    pub fn replace_projects(&mut self, projects: Vec<Project>, at_ms: i64) {
        if self.open.is_none() {
            if let Some(id) = &self.project_id {
                if !projects.iter().any(|p| &p.id == id) {
                    self.project_id = None;
                }
            }
        }
        self.projects = projects;
        self.projects_at = at_ms;
    }

    pub fn start(
        &mut self,
        people: &[Person],
        now_ms: i64,
        entry_id: String,
    ) -> Result<(), StartError> {
        if self.open.is_some() {
            return Err(StartError::AlreadyRunning);
        }
        let who = match &self.who {
            Some(id) if people.iter().any(|p| &p.id == id) => id.clone(),
            _ => return Err(StartError::NeedWho),
        };
        let project = self
            .projects
            .iter()
            .find(|p| Some(&p.id) == self.project_id.as_ref())
            .cloned()
            .ok_or(StartError::NeedProject)?;
        self.open = Some(OpenTask {
            entry_id,
            project_id: project.id,
            project_name: project.name,
            project_url: project.url,
            who,
            start_ms: now_ms,
            beat_ms: now_ms,
            alerted: false,
        });
        Ok(())
    }

    pub fn stop(&mut self, end_ms: i64) -> StopResult {
        let Some(open) = self.open.take() else {
            return StopResult::Idle;
        };
        let end = end_ms.max(open.start_ms);
        if end - open.start_ms < MIN_TASK_MS {
            return StopResult::Ignored { at_ms: end };
        }
        self.queue.push(QueueEntry {
            entry_id: open.entry_id,
            project_id: open.project_id,
            project_name: open.project_name,
            project_url: open.project_url,
            who: open.who,
            start_ms: open.start_ms,
            end_ms: end,
            attempts: 0,
        });
        StopResult::Queued { at_ms: end }
    }

    pub fn close_at_beat(&mut self, reason: CloseReason) -> Option<CloseNote> {
        let at = self.open.as_ref()?.beat_ms;
        let result = self.stop(at);
        Some(CloseNote {
            at_ms: at,
            reason,
            result,
        })
    }

    pub fn reconcile_gap(&mut self, now_ms: i64) -> Option<CloseNote> {
        let beat = self.open.as_ref()?.beat_ms;
        if now_ms.saturating_sub(beat) > GAP_MS {
            self.close_at_beat(CloseReason::Gap)
        } else {
            None
        }
    }

    pub fn beat(&mut self, now_ms: i64) -> Beat {
        let Some(open) = self.open.as_ref() else {
            return Beat::none();
        };
        if now_ms.saturating_sub(open.beat_ms) > GAP_MS {
            let name = open.project_name.clone();
            return Beat {
                closed: self.close_at_beat(CloseReason::Gap),
                alert: false,
                project_name: name,
            };
        }
        let mut alert = false;
        let name = open.project_name.clone();
        if let Some(open) = self.open.as_mut() {
            if now_ms.saturating_sub(open.beat_ms) >= BEAT_MS {
                open.beat_ms = now_ms;
            }
            if !open.alerted && now_ms.saturating_sub(open.start_ms) > LONG_RUN_MS {
                open.alerted = true;
                alert = true;
            }
        }
        Beat {
            closed: None,
            alert,
            project_name: name,
        }
    }

    pub fn finish_head(&mut self, url: String) {
        if self.queue.is_empty() {
            return;
        }
        let entry = self.queue.remove(0);
        self.last = Some(LastEntry {
            name: entry.project_name,
            start_ms: entry.start_ms,
            end_ms: entry.end_ms,
            url,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    Sleep,
    Lock,
    Quit,
    Gap,
}

impl CloseReason {
    pub fn message(self, hm: &str) -> String {
        match self {
            CloseReason::Sleep => format!("Tâche close à {hm} : le Mac était en veille."),
            CloseReason::Lock => format!("Tâche close à {hm} : la session était verrouillée."),
            CloseReason::Quit | CloseReason::Gap => {
                format!("Tâche close à {hm} : l'app était fermée.")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseNote {
    pub at_ms: i64,
    pub reason: CloseReason,
    pub result: StopResult,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopResult {
    Idle,
    Ignored { at_ms: i64 },
    Queued { at_ms: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beat {
    pub closed: Option<CloseNote>,
    pub alert: bool,
    pub project_name: String,
}

impl Beat {
    fn none() -> Self {
        Self {
            closed: None,
            alert: false,
            project_name: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartError {
    AlreadyRunning,
    NeedWho,
    NeedProject,
}

impl StartError {
    pub fn message(self) -> &'static str {
        match self {
            StartError::AlreadyRunning => "",
            StartError::NeedWho => "Choisissez qui vous êtes.",
            StartError::NeedProject => "Choisissez un projet.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub version: u32,
    pub config: Config,
    pub session: Session,
}

impl Document {
    pub fn empty() -> Self {
        Self {
            version: DOC_VERSION,
            config: Config::empty(),
            session: Session::empty(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputFault {
    pub field: String,
    pub message: String,
}

/// Settings draft for `NotionClient::check` / shell check+save. Not persisted as-is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub time_input: String,
    pub projects_input: String,
    pub people: Vec<Person>,
    pub fields: Fields,
}

pub fn validate_inputs(draft: &Draft) -> Vec<InputFault> {
    let mut faults = Vec::new();
    if notion_id_from_input(&draft.time_input).is_none() {
        faults.push(InputFault {
            field: "time".into(),
            message: "Collez un lien Notion ou un identifiant.".into(),
        });
    }
    if notion_id_from_input(&draft.projects_input).is_none() {
        faults.push(InputFault {
            field: "projects".into(),
            message: "Collez un lien Notion ou un identifiant.".into(),
        });
    }
    if draft.people.is_empty() {
        faults.push(InputFault {
            field: "people".into(),
            message: "Ajoutez au moins une personne.".into(),
        });
    }
    for person in &draft.people {
        let name = person.name.trim();
        if name.is_empty() {
            faults.push(InputFault {
                field: "people".into(),
                message: "Chaque personne a besoin d'un nom.".into(),
            });
        }
        if dashed_uuid(&person.id).is_none() {
            let who = if name.is_empty() {
                "une personne"
            } else {
                name
            };
            faults.push(InputFault {
                field: "people".into(),
                message: format!("Identifiant Notion invalide pour {who}."),
            });
        }
    }
    for (key, value) in draft.fields.named() {
        if value.trim().is_empty() {
            faults.push(InputFault {
                field: key.into(),
                message: "Nom de champ vide.".into(),
            });
        }
    }
    faults
}

pub fn clean_people(people: &[Person]) -> Vec<Person> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for person in people {
        let name: String = person.name.trim().chars().take(40).collect();
        let Some(id) = dashed_uuid(&person.id) else {
            continue;
        };
        if name.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        out.push(Person { name, id });
    }
    out
}

pub fn dashed_uuid(input: &str) -> Option<String> {
    let hex: String = input
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

pub fn notion_id_from_input(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("collection://") {
        return dashed_uuid(rest);
    }
    if lower.starts_with("http://") {
        return None;
    }
    if lower.starts_with("https://") {
        let path = lower.split(['?', '#']).next().unwrap_or("");
        let compact: String = path.chars().filter(|c| *c != '-').collect();
        return trailing_uuid(&compact);
    }
    dashed_uuid(&lower)
}

fn trailing_uuid(compact: &str) -> Option<String> {
    let bytes = compact.as_bytes();
    if bytes.len() < 32 {
        return None;
    }
    let start = bytes.len() - 32;
    let tail = compact.get(start..)?;
    if !tail.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    dashed_uuid(tail)
}

pub fn accept_toggle(now_ms: i64, last_ms: i64) -> bool {
    now_ms.saturating_sub(last_ms) >= TOGGLE_GAP_MS
}

pub fn tray_clock(elapsed_ms: i64) -> String {
    let mins = (elapsed_ms.max(0) / 60_000) as u64;
    format!("{}:{:02}", mins / 60, mins % 60)
}

pub fn clock_hm(ms: i64, offset_seconds: i32) -> String {
    let shifted = shift(ms, offset_seconds);
    format!("{:02}:{:02}", shifted.hour(), shifted.minute())
}

pub fn calendar_date(ms: i64, offset_seconds: i32) -> String {
    let shifted = shift(ms, offset_seconds);
    format!(
        "{:04}-{:02}-{:02}",
        shifted.year(),
        shifted.month(),
        shifted.day()
    )
}

pub fn utc_stamp(ms: i64) -> String {
    let dt = DateTime::from_timestamp_millis(ms).unwrap_or_else(unix_epoch);
    dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn local_offset_seconds() -> i32 {
    chrono::Local::now().offset().local_minus_utc()
}

/// Internal integration token shape for v1 auth (not OAuth / MCP).
pub fn token_shape_ok(token: &str) -> bool {
    let token = token.trim();
    (20..=200).contains(&token.len())
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn wall_jumped(prev_wall_ms: i64, prev_mono_ms: i64, wall_ms: i64, mono_ms: i64) -> bool {
    let wall = wall_ms.saturating_sub(prev_wall_ms);
    let mono = mono_ms.saturating_sub(prev_mono_ms);
    wall > mono.saturating_add(2_000)
}

fn shift(ms: i64, offset_seconds: i32) -> DateTime<chrono::Utc> {
    DateTime::from_timestamp_millis(ms.saturating_add(offset_seconds as i64 * 1000))
        .unwrap_or_else(unix_epoch)
}

fn unix_epoch() -> DateTime<chrono::Utc> {
    DateTime::from_timestamp_millis(0).expect("unix epoch")
}

pub fn new_entry_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom_fallback(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    dashed_uuid(&hex).unwrap_or(hex)
}

fn getrandom_fallback(bytes: &mut [u8; 16]) {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut hasher = DefaultHasher::new();
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .hash(&mut hasher);
    std::thread::current().id().hash(&mut hasher);
    let mixed = hasher.finish().to_le_bytes();
    bytes[..8].copy_from_slice(&mixed);
    let mut hasher = DefaultHasher::new();
    mixed.hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    bytes[8..].copy_from_slice(&hasher.finish().to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> Person {
        Person {
            name: "Ada".into(),
            id: "00000000-0000-4000-8000-000000000001".into(),
        }
    }

    fn project() -> Project {
        Project {
            id: "00000000-0000-4000-8000-000000000002".into(),
            url: "https://www.notion.so/00000000000040008000000000000002".into(),
            name: "Atlas".into(),
        }
    }

    fn ready() -> Session {
        let mut session = Session::empty();
        session.who = Some(person().id);
        session.projects = vec![project()];
        session.project_id = Some(project().id);
        session
    }

    #[test]
    fn short_task_is_dropped_and_five_seconds_is_kept() {
        let mut session = ready();
        session.start(&[person()], 1_000, "entry-1".into()).unwrap();
        assert_eq!(
            session.stop(1_000 + 4_999),
            StopResult::Ignored { at_ms: 5_999 }
        );
        assert!(session.queue.is_empty());
        assert!(session.open.is_none());

        session
            .start(&[person()], 10_000, "entry-2".into())
            .unwrap();
        assert_eq!(
            session.stop(10_000 + 5_000),
            StopResult::Queued { at_ms: 15_000 }
        );
        assert_eq!(session.queue.len(), 1);
        assert_eq!(session.queue[0].entry_id, "entry-2");
        assert_eq!(session.queue[0].end_ms - session.queue[0].start_ms, 5_000);
    }

    #[test]
    fn gap_closes_at_the_last_beat_and_a_second_close_is_idle() {
        let mut session = ready();
        session.start(&[person()], 0, "entry".into()).unwrap();
        // Last beat must be past MIN_TASK_MS so a gap close is queued, not ignored.
        session.open.as_mut().unwrap().beat_ms = 10_000;
        assert!(session.reconcile_gap(10_000 + GAP_MS).is_none());
        assert!(session.open.is_some());
        let note = session.reconcile_gap(10_000 + GAP_MS + 1).unwrap();
        assert_eq!(note.at_ms, 10_000);
        assert_eq!(note.reason, CloseReason::Gap);
        assert_eq!(note.result, StopResult::Queued { at_ms: 10_000 });
        assert!(session.reconcile_gap(9_000_000).is_none());
        assert_eq!(session.stop(9_000_000), StopResult::Idle);
    }

    #[test]
    fn beat_across_a_gap_does_not_extend_the_task() {
        let mut session = ready();
        session.start(&[person()], 0, "entry".into()).unwrap();
        session.open.as_mut().unwrap().beat_ms = 10_000;
        let beat = session.beat(10_000 + GAP_MS + 5);
        assert!(beat.closed.is_some());
        assert!(session.open.is_none());
        assert_eq!(session.queue[0].end_ms, 10_000);
    }

    #[test]
    fn beat_updates_and_the_three_hour_alert_fires_once() {
        let mut session = ready();
        session.start(&[person()], 0, "entry".into()).unwrap();
        let early = session.beat(BEAT_MS - 1);
        assert!(!early.alert);
        assert_eq!(session.open.as_ref().unwrap().beat_ms, 0);
        let moved = session.beat(BEAT_MS);
        assert_eq!(session.open.as_ref().unwrap().beat_ms, BEAT_MS);
        assert!(!moved.alert);
        // Advance the last beat so the long-run check is not treated as a gap.
        session.open.as_mut().unwrap().beat_ms = LONG_RUN_MS;
        let first = session.beat(LONG_RUN_MS + 1);
        assert!(first.alert);
        let second = session.beat(LONG_RUN_MS + 2);
        assert!(!second.alert);
        assert!(session.open.as_ref().unwrap().alerted);
    }

    #[test]
    fn running_task_ignores_a_new_person_or_project() {
        let mut session = ready();
        session.start(&[person()], 0, "entry".into()).unwrap();
        let other = Person {
            name: "Bea".into(),
            id: "00000000-0000-4000-8000-000000000003".into(),
        };
        assert!(!session.choose_who(&[person(), other.clone()], &other.id));
        assert!(!session.choose_project("00000000-0000-4000-8000-000000000004"));
        assert_eq!(session.who.as_deref(), Some(person().id.as_str()));
    }

    #[test]
    fn close_reasons_use_the_beat_instant() {
        let mut session = ready();
        session.start(&[person()], 50_000, "entry".into()).unwrap();
        session.open.as_mut().unwrap().beat_ms = 80_000;
        let note = session.close_at_beat(CloseReason::Sleep).unwrap();
        assert_eq!(note.at_ms, 80_000);
        assert!(note.reason.message("01:20").contains("veille"));
        assert_eq!(session.queue[0].end_ms, 80_000);
    }

    #[test]
    fn wall_jump_marks_sleep_and_toggle_is_debounced() {
        assert!(!wall_jumped(0, 0, 3_000, 2_900));
        assert!(wall_jumped(0, 0, 10_000, 1_000));
        assert!(!accept_toggle(1_000, 700));
        assert!(accept_toggle(1_000, 600));
    }

    #[test]
    fn ids_and_dates_are_stable() {
        assert_eq!(
            dashed_uuid("0000000000004000800000000000000A").as_deref(),
            Some("00000000-0000-4000-8000-00000000000a")
        );
        assert!(
            notion_id_from_input("http://www.notion.so/00000000000040008000000000000001").is_none()
        );
        assert_eq!(
            notion_id_from_input(
                "https://www.notion.so/Atlas-00000000000040008000000000000002?pvs=1"
            )
            .as_deref(),
            Some("00000000-0000-4000-8000-000000000002")
        );
        assert_eq!(calendar_date(0, 0), "1970-01-01");
        assert_eq!(calendar_date(0, 3600), "1970-01-01");
        assert_eq!(utc_stamp(1_000), "1970-01-01T00:00:01Z");
        assert_eq!(tray_clock(3_600_000 + 5 * 60_000), "1:05");
        assert_eq!(clock_hm(0, 3600), "01:00");
    }

    #[test]
    fn document_rejects_a_token_field() {
        let raw = r#"{"version":1,"config":{"timeDs":"","projectsDs":"","timeUrl":"","people":[],"fields":{"title":"Name","project":"Projects","start":"Start Time","end":"End Time","member":"Team Member","entryId":"Entry ID","projectTitle":"Name","projectStatus":"Status","doneStatus":"Complete"},"statusKind":"status","token":"present"},"session":{"who":null,"projectId":null,"projects":[],"projectsAt":0,"open":null,"queue":[],"last":null}}"#;
        assert!(serde_json::from_str::<Document>(raw).is_err());
    }

    #[test]
    fn saved_shape_has_no_secret_key() {
        let doc = Document::empty();
        let value = serde_json::to_value(&doc).unwrap();
        assert!(secret_key(&value).is_none());
    }

    fn secret_key(value: &serde_json::Value) -> Option<String> {
        match value {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    let lower = key.to_ascii_lowercase();
                    if lower.contains("token")
                        || lower.contains("secret")
                        || lower == "authorization"
                    {
                        return Some(key.clone());
                    }
                    if let Some(found) = secret_key(child) {
                        return Some(found);
                    }
                }
                None
            }
            serde_json::Value::Array(items) => items.iter().find_map(secret_key),
            _ => None,
        }
    }
}
