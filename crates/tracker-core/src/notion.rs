use crate::{
    calendar_date, dashed_uuid, notion_id_from_input, utc_stamp, Config, Draft, Person, Project,
    QueueEntry, StatusKind,
};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::time::Duration;
use url::Url;

pub const NOTION_VERSION: &str = "2026-03-11";
const PAGE_CAP: usize = 20;

#[derive(Debug, PartialEq, Eq)]
pub enum NotionError {
    Offline,
    Unauthorized,
    Forbidden,
    NotFound,
    RateLimited,
    BadRef,
    NotABase,
    ManySources,
    Api(u16),
}

impl NotionError {
    pub fn text(&self) -> &'static str {
        match self {
            NotionError::Offline | NotionError::RateLimited => {
                "Notion ne répond pas. Réessayez dans un instant."
            }
            NotionError::Unauthorized => "Jeton refusé. Vérifiez le jeton dans Réglages.",
            NotionError::Forbidden => "Cette base n'est pas partagée avec l'intégration.",
            NotionError::NotFound => "Base introuvable.",
            NotionError::BadRef => "lien ou identifiant non reconnu.",
            NotionError::NotABase => "ce lien ne mène pas à une base.",
            NotionError::ManySources => {
                "cette base a plusieurs sources. Collez l'identifiant de la source."
            }
            NotionError::Api(_) => "Échec de synchro. Réessayez.",
        }
    }
}

pub trait Transport {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, NotionError>;
}

pub struct NotionClient<T> {
    transport: T,
}

impl<T: Transport> NotionClient<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    pub fn resolve(&self, input: &str) -> Result<SourceInfo, NotionError> {
        let id = notion_id_from_input(input).ok_or(NotionError::BadRef)?;
        match self.retrieve_source(&id) {
            Ok(info) => Ok(info),
            Err(NotionError::NotFound) => self.resolve_database(&id),
            Err(err) => Err(err),
        }
    }

    pub fn list_projects(&self, cfg: &Config) -> Result<Vec<Project>, NotionError> {
        let mut projects = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..PAGE_CAP {
            let body = project_query(cfg, cursor.as_deref());
            let path = ds_path(&cfg.projects_ds, "/query")?;
            let page = self.transport.exchange("POST", &path, Some(&body))?;
            projects.extend(projects_from_page(&page, &cfg.fields.project_title));
            let more = page
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            cursor = page
                .get("next_cursor")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if !more || cursor.is_none() {
                break;
            }
        }
        projects.sort_by_key(|a| a.name.to_lowercase());
        projects.dedup_by(|a, b| a.id == b.id);
        Ok(projects)
    }

    pub fn find_entry(&self, cfg: &Config, entry_id: &str) -> Result<Option<String>, NotionError> {
        let body = json!({
            "filter": entry_filter(&cfg.fields.entry_id, entry_id),
            "page_size": 1,
            "result_type": "page",
        });
        let path = ds_path(&cfg.time_ds, "/query")?;
        let page = self.transport.exchange("POST", &path, Some(&body))?;
        let results = page.get("results").and_then(|v| v.as_array());
        let Some(first) = results.and_then(|rows| rows.first()) else {
            return Ok(None);
        };
        Ok(Some(page_url(first)))
    }

    pub fn push_one(
        &self,
        cfg: &Config,
        entry: &QueueEntry,
        offset_seconds: i32,
    ) -> Result<String, NotionError> {
        if let Some(url) = self.find_entry(cfg, &entry.entry_id)? {
            return Ok(url);
        }
        let body = entry_body(cfg, entry, offset_seconds);
        let created = self.transport.exchange("POST", "/v1/pages", Some(&body))?;
        Ok(page_url(&created))
    }

    /// Resolve bases, assess schema, list active projects. Report line semantics
    /// are frozen for GPUI settings-parity (ok / warn / fail French copy).
    pub fn check(&self, draft: &Draft) -> CheckReport {
        let mut report = CheckReport::new();
        let time = match self.resolve(&draft.time_input) {
            Ok(info) => {
                report.lines.push(Line::ok(format!(
                    "Time Tracking : {}.",
                    shown_title(&info.title)
                )));
                Some(info)
            }
            Err(err) => {
                report.time_error = err.text().to_string();
                report
                    .lines
                    .push(Line::fail(format!("Time Tracking : {}.", err.text())));
                report.ok = false;
                None
            }
        };
        let projects = match self.resolve(&draft.projects_input) {
            Ok(info) => {
                report
                    .lines
                    .push(Line::ok(format!("Projets : {}.", shown_title(&info.title))));
                Some(info)
            }
            Err(err) => {
                report.projects_error = err.text().to_string();
                report
                    .lines
                    .push(Line::fail(format!("Projets : {}.", err.text())));
                report.ok = false;
                None
            }
        };
        let (Some(time), Some(projects)) = (time, projects) else {
            return report;
        };
        let assessment = assess(&time, &projects, &draft.fields);
        report.lines.extend(assessment.lines);
        report.ok = report.ok && assessment.ok;
        report.status_kind = assessment.status_kind;
        report.time_ds = time.id.clone();
        report.projects_ds = projects.id.clone();
        report.time_url = remembered_url(&draft.time_input, &time.url);
        if !report.ok {
            return report;
        }
        let mut cfg = Config::empty();
        cfg.projects_ds = projects.id;
        cfg.fields = draft.fields.clone();
        cfg.status_kind = assessment.status_kind;
        match self.list_projects(&cfg) {
            Ok(list) => {
                let n = list.len();
                let text = if n == 1 {
                    "1 projet actif.".to_string()
                } else {
                    format!("{n} projets actifs.")
                };
                report.lines.push(Line::ok(text));
                report.projects = list;
            }
            Err(err) => {
                report.ok = false;
                report.lines.push(Line::fail(err.text().to_string()));
            }
        }
        report
    }

    /// List workspace people visible to the integration (`GET /v1/users`).
    /// Bots are skipped. Empty on Forbidden (restricted tokens) — caller keeps manual UUID path.
    pub fn list_users(&self) -> Result<Vec<Person>, NotionError> {
        let mut people = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..PAGE_CAP {
            let path = match cursor.as_deref() {
                Some(next) => format!("/v1/users?page_size=100&start_cursor={next}"),
                None => "/v1/users?page_size=100".into(),
            };
            let page = self.transport.exchange("GET", &path, None)?;
            if let Some(results) = page.get("results").and_then(|v| v.as_array()) {
                for row in results {
                    if row.get("type").and_then(|v| v.as_str()) != Some("person") {
                        continue;
                    }
                    let Some(id) = row.get("id").and_then(|v| v.as_str()).and_then(dashed_uuid)
                    else {
                        continue;
                    };
                    let name = row
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if name.is_empty() {
                        continue;
                    }
                    people.push(Person { name, id });
                }
            }
            let more = page
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            cursor = page
                .get("next_cursor")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if !more || cursor.is_none() {
                break;
            }
        }
        people.sort_by_key(|a| a.name.to_lowercase());
        people.dedup_by(|a, b| a.id == b.id);
        Ok(people)
    }

    /// Search databases the integration can see, then resolve each to a data source.
    /// Used by the Bases wizard step; paste override remains available.
    pub fn search_accessible_bases(&self, query: &str) -> Result<Vec<AccessibleBase>, NotionError> {
        let mut bases = Vec::new();
        let mut cursor: Option<String> = None;
        let trimmed = query.trim();
        for _ in 0..PAGE_CAP {
            let mut body = json!({
                "filter": { "value": "database", "property": "object" },
                "page_size": 25
            });
            if !trimmed.is_empty() {
                body["query"] = json!(trimmed);
            }
            if let Some(next) = cursor.as_deref() {
                body["start_cursor"] = json!(next);
            }
            let page = self.transport.exchange("POST", "/v1/search", Some(&body))?;
            if let Some(results) = page.get("results").and_then(|v| v.as_array()) {
                for row in results {
                    let Some(db_id) = row.get("id").and_then(|v| v.as_str()).and_then(dashed_uuid)
                    else {
                        continue;
                    };
                    let title = rich_text(row.get("title")).unwrap_or_else(|| "Sans titre".into());
                    let url = row
                        .get("url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    match self.resolve_database(&db_id) {
                        Ok(info) => bases.push(AccessibleBase {
                            id: info.id,
                            title: if info.title.is_empty() {
                                title
                            } else {
                                info.title
                            },
                            url: if info.url.is_empty() { url } else { info.url },
                        }),
                        Err(NotionError::ManySources) => bases.push(AccessibleBase {
                            id: db_id,
                            title: format!("{title} (plusieurs sources)"),
                            url,
                        }),
                        Err(_) => continue,
                    }
                }
            }
            let more = page
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            cursor = page
                .get("next_cursor")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if !more || cursor.is_none() {
                break;
            }
        }
        bases.sort_by_key(|a| a.title.to_lowercase());
        bases.dedup_by(|a, b| a.id == b.id);
        Ok(bases)
    }

    /// Lightweight token ping used by the Connect wizard step.
    pub fn ping(&self) -> Result<(), NotionError> {
        self.transport.exchange("GET", "/v1/users/me", None)?;
        Ok(())
    }

    fn retrieve_source(&self, id: &str) -> Result<SourceInfo, NotionError> {
        let path = ds_path(id, "")?;
        let value = self.transport.exchange("GET", &path, None)?;
        parse_source(&value).ok_or(NotionError::NotABase)
    }

    fn resolve_database(&self, id: &str) -> Result<SourceInfo, NotionError> {
        let path = format!("/v1/databases/{id}");
        let value = match self.transport.exchange("GET", &path, None) {
            Ok(value) => value,
            Err(NotionError::NotFound) => return Err(NotionError::NotABase),
            Err(err) => return Err(err),
        };
        let sources = value
            .get("data_sources")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let ids: Vec<String> = sources
            .iter()
            .filter_map(|row| row.get("id").and_then(|v| v.as_str()))
            .filter_map(dashed_uuid)
            .collect();
        match ids.as_slice() {
            [one] => self.retrieve_source(one),
            [] => Err(NotionError::NotABase),
            _ => Err(NotionError::ManySources),
        }
    }
}

fn ds_path(id: &str, suffix: &str) -> Result<String, NotionError> {
    let id = dashed_uuid(id).ok_or(NotionError::BadRef)?;
    Ok(format!("/v1/data_sources/{id}{suffix}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInfo {
    pub id: String,
    pub title: String,
    pub url: String,
    pub properties: BTreeMap<String, PropInfo>,
}

/// A database / data source the integration can see (Bases picker).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessibleBase {
    pub id: String,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropInfo {
    pub kind: String,
    pub options: Vec<String>,
    pub relation_data_source: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub ok: bool,
    pub warn: bool,
    pub text: String,
}

impl Line {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            ok: true,
            warn: false,
            text: text.into(),
        }
    }

    pub fn fail(text: impl Into<String>) -> Self {
        Self {
            ok: false,
            warn: false,
            text: text.into(),
        }
    }

    fn warn(text: impl Into<String>) -> Self {
        Self {
            ok: false,
            warn: true,
            text: text.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckReport {
    pub ok: bool,
    pub lines: Vec<Line>,
    pub time_error: String,
    pub projects_error: String,
    pub time_ds: String,
    pub projects_ds: String,
    pub time_url: String,
    pub status_kind: StatusKind,
    pub projects: Vec<Project>,
}

impl CheckReport {
    fn new() -> Self {
        Self {
            ok: true,
            lines: Vec::new(),
            time_error: String::new(),
            projects_error: String::new(),
            time_ds: String::new(),
            projects_ds: String::new(),
            time_url: String::new(),
            status_kind: StatusKind::Status,
            projects: Vec::new(),
        }
    }
}

struct Assessment {
    ok: bool,
    lines: Vec<Line>,
    status_kind: StatusKind,
}

pub fn parse_source(value: &Value) -> Option<SourceInfo> {
    if value.get("object").and_then(|v| v.as_str()) != Some("data_source") {
        return None;
    }
    let id = dashed_uuid(value.get("id")?.as_str()?)?;
    let title = rich_text(value.get("title")).or_else(|| {
        value
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    });
    let url = value
        .get("url")
        .and_then(|v| v.as_str())
        .filter(|u| notion_https(u))
        .unwrap_or("")
        .to_string();
    let mut properties = BTreeMap::new();
    let props = value.get("properties")?.as_object()?;
    for (name, prop) in props {
        let kind = prop
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if kind.is_empty() {
            continue;
        }
        properties.insert(
            name.clone(),
            PropInfo {
                options: option_names(prop, &kind),
                relation_data_source: relation_source(prop, &kind),
                kind,
            },
        );
    }
    Some(SourceInfo {
        id,
        title: title.unwrap_or_default(),
        url,
        properties,
    })
}

fn option_names(prop: &Value, kind: &str) -> Vec<String> {
    let bag = prop.get(kind).unwrap_or(prop);
    let mut names = Vec::new();
    if let Some(options) = bag.get("options").and_then(|v| v.as_array()) {
        for option in options {
            if let Some(name) = option.get("name").and_then(|v| v.as_str()) {
                names.push(name.to_string());
            }
        }
    }
    if let Some(groups) = bag.get("groups").and_then(|v| v.as_object()) {
        for group in groups.values() {
            let Some(items) = group.as_array() else {
                continue;
            };
            for option in items {
                if let Some(name) = option.get("name").and_then(|v| v.as_str()) {
                    if !names.iter().any(|n| n == name) {
                        names.push(name.to_string());
                    }
                }
            }
        }
    }
    names
}

fn relation_source(prop: &Value, kind: &str) -> Option<String> {
    if kind != "relation" {
        return None;
    }
    prop.get("relation")
        .and_then(|v| v.get("data_source_id"))
        .and_then(|v| v.as_str())
        .and_then(dashed_uuid)
}

fn assess(time: &SourceInfo, projects: &SourceInfo, fields: &crate::Fields) -> Assessment {
    let specs = [
        (
            "title",
            fields.title.as_str(),
            "Time Tracking",
            &["title"][..],
        ),
        (
            "project",
            fields.project.as_str(),
            "Time Tracking",
            &["relation"][..],
        ),
        (
            "start",
            fields.start.as_str(),
            "Time Tracking",
            &["date"][..],
        ),
        ("end", fields.end.as_str(), "Time Tracking", &["date"][..]),
        (
            "member",
            fields.member.as_str(),
            "Time Tracking",
            &["people"][..],
        ),
        (
            "entry",
            fields.entry_id.as_str(),
            "Time Tracking",
            &["rich_text"][..],
        ),
        (
            "ptitle",
            fields.project_title.as_str(),
            "Projets",
            &["title"][..],
        ),
        (
            "pstatus",
            fields.project_status.as_str(),
            "Projets",
            &["status", "select"][..],
        ),
    ];
    let mut lines = Vec::new();
    let mut ok = true;
    let mut found = 0;
    let mut status_kind = StatusKind::Status;
    for (key, name, base, kinds) in specs {
        let source = if base == "Time Tracking" {
            time
        } else {
            projects
        };
        let Some(prop) = source.properties.get(name) else {
            ok = false;
            lines.push(Line::fail(format!(
                "Champ introuvable dans {base} : \"{name}\"."
            )));
            continue;
        };
        if !kinds.contains(&prop.kind.as_str()) {
            ok = false;
            lines.push(Line::fail(format!(
                "Champ \"{name}\" : type {} attendu, {} trouvé.",
                type_fr(kinds[0]),
                type_fr(&prop.kind)
            )));
            continue;
        }
        found += 1;
        if key == "pstatus" {
            status_kind = if prop.kind == "select" {
                StatusKind::Select
            } else {
                StatusKind::Status
            };
            if !prop.options.is_empty() && !prop.options.iter().any(|n| n == &fields.done_status) {
                lines.push(Line::warn(format!(
                    "Statut \"{}\" introuvable : les projets terminés restent dans la liste.",
                    fields.done_status
                )));
            }
        }
        if key == "project" {
            if let Some(target) = &prop.relation_data_source {
                if target != &projects.id {
                    ok = false;
                    lines.push(Line::fail(format!(
                        "Le champ \"{name}\" pointe vers une autre base que Projets."
                    )));
                }
            }
        }
    }
    if found == specs.len() {
        lines.push(Line::ok(format!("{found} champs reconnus.")));
    }
    Assessment {
        ok,
        lines,
        status_kind,
    }
}

pub fn project_query(cfg: &Config, cursor: Option<&str>) -> Value {
    let mut body = Map::new();
    body.insert("filter".into(), not_done_filter(cfg));
    body.insert(
        "sorts".into(),
        json!([{ "property": cfg.fields.project_title, "direction": "ascending" }]),
    );
    body.insert("page_size".into(), json!(100));
    body.insert("result_type".into(), json!("page"));
    if let Some(cursor) = cursor {
        body.insert("start_cursor".into(), json!(cursor));
    }
    Value::Object(body)
}

fn not_done_filter(cfg: &Config) -> Value {
    let kind = match cfg.status_kind {
        StatusKind::Status => "status",
        StatusKind::Select => "select",
    };
    json!({
        "or": [
            { "property": cfg.fields.project_status, kind: { "is_empty": true } },
            { "property": cfg.fields.project_status, kind: { "does_not_equal": cfg.fields.done_status } }
        ]
    })
}

pub fn entry_filter(field: &str, entry_id: &str) -> Value {
    json!({
        "property": field,
        "rich_text": { "equals": entry_id }
    })
}

pub fn entry_body(cfg: &Config, entry: &QueueEntry, offset_seconds: i32) -> Value {
    let fields = &cfg.fields;
    let title = cut(
        &format!(
            "{} — {}",
            entry.project_name.trim(),
            calendar_date(entry.start_ms, offset_seconds)
        ),
        200,
    );
    let mut properties = Map::new();
    properties.insert(
        fields.title.clone(),
        json!({ "title": [{ "text": { "content": title } }] }),
    );
    properties.insert(
        fields.project.clone(),
        json!({ "relation": [{ "id": entry.project_id }] }),
    );
    properties.insert(
        fields.start.clone(),
        json!({ "date": { "start": utc_stamp(entry.start_ms) } }),
    );
    properties.insert(
        fields.end.clone(),
        json!({ "date": { "start": utc_stamp(entry.end_ms) } }),
    );
    properties.insert(
        fields.member.clone(),
        json!({ "people": [{ "object": "user", "id": entry.who }] }),
    );
    properties.insert(
        fields.entry_id.clone(),
        json!({ "rich_text": [{ "text": { "content": entry.entry_id } }] }),
    );
    json!({
        "parent": { "type": "data_source_id", "data_source_id": cfg.time_ds },
        "properties": properties
    })
}

fn projects_from_page(page: &Value, title_field: &str) -> Vec<Project> {
    let Some(rows) = page.get("results").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| project_from_page(row, title_field))
        .collect()
}

fn project_from_page(row: &Value, title_field: &str) -> Option<Project> {
    if row.get("in_trash").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    if row.get("object").and_then(|v| v.as_str()) == Some("data_source") {
        return None;
    }
    let id = dashed_uuid(row.get("id")?.as_str()?)?;
    let name = row
        .get("properties")
        .and_then(|p| p.get(title_field))
        .and_then(|p| rich_text(p.get("title")))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Sans nom".into());
    let url = page_url(row);
    if !notion_https(&url) {
        return None;
    }
    Some(Project { id, url, name })
}

fn page_url(page: &Value) -> String {
    if let Some(url) = page.get("url").and_then(|v| v.as_str()) {
        if notion_https(url) {
            return strip_query(url);
        }
    }
    let Some(id) = page
        .get("id")
        .and_then(|v| v.as_str())
        .and_then(dashed_uuid)
    else {
        return String::new();
    };
    let compact = id.replace('-', "");
    format!("https://www.notion.so/{compact}")
}

fn rich_text(value: Option<&Value>) -> Option<String> {
    let items = value?.as_array()?;
    let text: String = items
        .iter()
        .filter_map(|item| item.get("plain_text").and_then(|v| v.as_str()))
        .collect();
    Some(text)
}

pub fn notion_https(url: &str) -> bool {
    let Ok(parsed) = Url::parse(url.trim()) else {
        return false;
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    matches!(
        parsed.host_str(),
        Some("www.notion.so" | "notion.so" | "app.notion.com" | "www.notion.com")
    )
}

pub fn remembered_url(input: &str, source_url: &str) -> String {
    if notion_https(input) {
        return strip_query(input.trim());
    }
    if notion_https(source_url) {
        return strip_query(source_url.trim());
    }
    String::new()
}

fn strip_query(url: &str) -> String {
    url.split(['?', '#']).next().unwrap_or(url).to_string()
}

fn shown_title(title: &str) -> &str {
    if title.trim().is_empty() {
        "base lue"
    } else {
        title
    }
}

fn type_fr(kind: &str) -> &str {
    match kind {
        "title" => "titre",
        "relation" => "relation",
        "date" => "date",
        "people" | "person" => "personne",
        "rich_text" | "text" => "texte",
        "status" => "statut",
        "select" => "sélection",
        "formula" => "formule",
        other => other,
    }
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let trimmed: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{trimmed}…")
}

pub struct ReqwestTransport {
    http: reqwest::blocking::Client,
    token: String,
}

impl std::fmt::Debug for ReqwestTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReqwestTransport([redacted])")
    }
}

impl ReqwestTransport {
    pub fn new(token: String) -> Result<Self, NotionError> {
        let http = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("NotionTimeTracker/1.0")
            .build()
            .map_err(|_| NotionError::Offline)?;
        Ok(Self { http, token })
    }
}

impl Transport for ReqwestTransport {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, NotionError> {
        let method = match method {
            "GET" => reqwest::Method::GET,
            "POST" => reqwest::Method::POST,
            _ => return Err(NotionError::Api(0)),
        };
        let url = format!("https://api.notion.com{path}");
        let mut request = self
            .http
            .request(method, &url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Notion-Version", NOTION_VERSION)
            .header("Accept", "application/json");
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = match request.send() {
            Ok(response) => response,
            Err(_) => return Err(NotionError::Offline),
        };
        let status = response.status().as_u16();
        if status == 204 {
            return Ok(Value::Null);
        }
        let bytes = response.bytes().map_err(|_| NotionError::Offline)?;
        if (200..300).contains(&status) {
            if bytes.is_empty() {
                return Ok(Value::Null);
            }
            return serde_json::from_slice(&bytes).map_err(|_| NotionError::Api(status));
        }
        Err(match status {
            401 => NotionError::Unauthorized,
            403 => NotionError::Forbidden,
            404 => NotionError::NotFound,
            429 => NotionError::RateLimited,
            500..=599 => NotionError::Offline,
            other => NotionError::Api(other),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fields, Person};
    use std::sync::Mutex;

    fn ids() -> (String, String, String) {
        (
            "00000000-0000-4000-8000-00000000000a".into(),
            "00000000-0000-4000-8000-00000000000b".into(),
            "00000000-0000-4000-8000-00000000000c".into(),
        )
    }

    #[test]
    fn list_users_skips_bots() {
        struct UsersFake;
        impl Transport for UsersFake {
            fn exchange(
                &self,
                method: &str,
                path: &str,
                _body: Option<&Value>,
            ) -> Result<Value, NotionError> {
                assert_eq!(method, "GET");
                assert!(path.starts_with("/v1/users"));
                Ok(json!({
                    "results": [
                        {
                            "object": "user",
                            "id": "00000000-0000-4000-8000-000000000011",
                            "type": "person",
                            "name": "Alex"
                        },
                        {
                            "object": "user",
                            "id": "00000000-0000-4000-8000-000000000012",
                            "type": "bot",
                            "name": "API"
                        },
                        {
                            "object": "user",
                            "id": "00000000-0000-4000-8000-000000000013",
                            "type": "person",
                            "name": "Demian"
                        }
                    ],
                    "has_more": false
                }))
            }
        }
        let people = NotionClient::new(UsersFake).list_users().unwrap();
        assert_eq!(people.len(), 2);
        assert_eq!(people[0].name, "Alex");
        assert_eq!(people[1].name, "Demian");
    }

    #[test]
    fn search_accessible_bases_resolves_single_source() {
        let (time_id, projects_id, _) = ids();
        struct SearchFake {
            time_id: String,
            projects_id: String,
        }
        impl Transport for SearchFake {
            fn exchange(
                &self,
                method: &str,
                path: &str,
                _body: Option<&Value>,
            ) -> Result<Value, NotionError> {
                if method == "POST" && path == "/v1/search" {
                    return Ok(json!({
                        "results": [{
                            "object": "database",
                            "id": "00000000-0000-4000-8000-0000000000aa",
                            "title": [{ "plain_text": "DB NC - Time Tracking" }],
                            "url": "https://www.notion.so/db"
                        }],
                        "has_more": false
                    }));
                }
                if method == "GET" && path == "/v1/databases/00000000-0000-4000-8000-0000000000aa" {
                    return Ok(json!({
                        "object": "database",
                        "data_sources": [{ "id": self.time_id }]
                    }));
                }
                if method == "GET" && path == format!("/v1/data_sources/{}", self.time_id) {
                    return Ok(source(&self.time_id, time_props(&self.projects_id)));
                }
                Err(NotionError::NotFound)
            }
        }
        let bases = NotionClient::new(SearchFake {
            time_id: time_id.clone(),
            projects_id,
        })
        .search_accessible_bases("")
        .unwrap();
        assert_eq!(bases.len(), 1);
        assert_eq!(bases[0].id, time_id);
        // Resolved source title ("Suivi" in the fixture) wins over the search hit title.
        assert_eq!(bases[0].title, "Suivi");
    }

    fn source(id: &str, properties: Value) -> Value {
        json!({
            "object": "data_source",
            "id": id,
            "title": [{ "plain_text": "Suivi" }],
            "url": "https://www.notion.so/suivi",
            "properties": properties
        })
    }

    fn time_props(projects_id: &str) -> Value {
        json!({
            "Name": { "type": "title", "title": {} },
            "Projects": { "type": "relation", "relation": { "data_source_id": projects_id } },
            "Start Time": { "type": "date", "date": {} },
            "End Time": { "type": "date", "date": {} },
            "Team Member": { "type": "people", "people": {} },
            "Entry ID": { "type": "rich_text", "rich_text": {} },
            "Hours": { "type": "formula", "formula": { "expression": "1" } }
        })
    }

    fn project_props() -> Value {
        json!({
            "Name": { "type": "title", "title": {} },
            "Status": {
                "type": "status",
                "status": { "options": [{ "name": "Complete" }, { "name": "Doing" }] }
            }
        })
    }

    struct Fake {
        calls: Mutex<Vec<(String, String, Option<Value>)>>,
        created: Mutex<bool>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                created: Mutex::new(false),
            }
        }
    }

    impl Fake {
        fn handle(
            &self,
            method: &str,
            path: &str,
            body: Option<&Value>,
        ) -> Result<Value, NotionError> {
            self.calls
                .lock()
                .unwrap()
                .push((method.to_string(), path.to_string(), body.cloned()));
            let (time_id, projects_id, _) = ids();
            if method == "GET" && path.ends_with(&time_id) {
                return Ok(source(&time_id, time_props(&projects_id)));
            }
            if method == "GET" && path.ends_with(&projects_id) {
                let mut value = source(&projects_id, project_props());
                value["title"] = json!([{ "plain_text": "Projets" }]);
                return Ok(value);
            }
            if method == "GET" && path.contains("/databases/") {
                return Ok(json!({
                    "data_sources": [{ "id": projects_id }]
                }));
            }
            if path.ends_with("/query") && path.contains(&projects_id) {
                return Ok(json!({
                    "results": [
                        {
                            "object": "page",
                            "id": "00000000-0000-4000-8000-0000000000d1",
                            "url": "https://www.notion.so/000000000000400080000000000000d1",
                            "in_trash": false,
                            "properties": { "Name": { "title": [{ "plain_text": "Zed" }] } }
                        },
                        {
                            "object": "page",
                            "id": "00000000-0000-4000-8000-0000000000d2",
                            "url": "https://www.notion.so/000000000000400080000000000000d2",
                            "properties": { "Name": { "title": [{ "plain_text": "Atlas" }] } }
                        },
                        {
                            "object": "page",
                            "id": "00000000-0000-4000-8000-0000000000d3",
                            "in_trash": true,
                            "properties": { "Name": { "title": [{ "plain_text": "Gone" }] } }
                        }
                    ],
                    "has_more": false
                }));
            }
            if path.ends_with("/query") && path.contains(&time_id) {
                if *self.created.lock().unwrap() {
                    return Ok(json!({
                        "results": [{
                            "object": "page",
                            "id": "00000000-0000-4000-8000-0000000000e1",
                            "url": "https://www.notion.so/deja"
                        }]
                    }));
                }
                return Ok(json!({ "results": [] }));
            }
            if method == "POST" && path == "/v1/pages" {
                *self.created.lock().unwrap() = true;
                return Ok(json!({
                    "object": "page",
                    "id": "00000000-0000-4000-8000-0000000000e1",
                    "url": "https://www.notion.so/cree"
                }));
            }
            Err(NotionError::NotFound)
        }
    }

    impl Transport for Fake {
        fn exchange(
            &self,
            method: &str,
            path: &str,
            body: Option<&Value>,
        ) -> Result<Value, NotionError> {
            self.handle(method, path, body)
        }
    }

    impl Transport for &Fake {
        fn exchange(
            &self,
            method: &str,
            path: &str,
            body: Option<&Value>,
        ) -> Result<Value, NotionError> {
            (*self).handle(method, path, body)
        }
    }

    fn cfg() -> Config {
        let (_, projects_id, _) = ids();
        Config {
            time_ds: ids().0,
            projects_ds: projects_id,
            time_url: String::new(),
            people: vec![Person {
                name: "Ada".into(),
                id: "00000000-0000-4000-8000-000000000001".into(),
            }],
            fields: Fields::default(),
            status_kind: StatusKind::Status,
        }
    }

    fn entry() -> QueueEntry {
        QueueEntry {
            entry_id: "00000000-0000-4000-8000-000000000099".into(),
            project_id: "00000000-0000-4000-8000-0000000000d2".into(),
            project_name: "Atlas".into(),
            project_url: "https://www.notion.so/000000000000400080000000000000d2".into(),
            who: "00000000-0000-4000-8000-000000000001".into(),
            start_ms: 1_700_000_000_000,
            end_ms: 1_700_003_600_000,
            attempts: 0,
        }
    }

    #[test]
    fn create_body_sends_only_the_six_properties_in_utc() {
        let body = entry_body(&cfg(), &entry(), 0);
        let props = body["properties"].as_object().unwrap();
        let mut keys: Vec<_> = props.keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            vec![
                "End Time",
                "Entry ID",
                "Name",
                "Projects",
                "Start Time",
                "Team Member"
            ]
        );
        assert!(body.to_string().contains("data_source_id"));
        assert!(!body.to_string().to_lowercase().contains("formula"));
        assert_eq!(
            body["properties"]["Start Time"]["date"]["start"],
            "2023-11-14T22:13:20Z"
        );
        assert!(body["properties"]["Name"]["title"][0]["text"]["content"]
            .as_str()
            .unwrap()
            .contains("Atlas — 2023-11-14"));
        assert_eq!(
            body["properties"]["Entry ID"]["rich_text"][0]["text"]["content"],
            entry().entry_id
        );
    }

    #[test]
    fn project_filter_keeps_empty_status_and_drops_complete() {
        let filter = project_query(&cfg(), None);
        let text = filter.to_string();
        assert!(text.contains("is_empty"));
        assert!(text.contains("does_not_equal"));
        assert!(text.contains("Complete"));
        assert_eq!(filter["result_type"], "page");
    }

    #[test]
    fn a_second_push_does_not_create_another_page() {
        let fake = Fake::new();
        let client = NotionClient::new(&fake);
        let first = client.push_one(&cfg(), &entry(), 0).unwrap();
        assert_eq!(first, "https://www.notion.so/cree");
        let second = client.push_one(&cfg(), &entry(), 0).unwrap();
        assert_eq!(second, "https://www.notion.so/deja");
        let posts = fake
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(method, path, _)| method == "POST" && path == "/v1/pages")
            .count();
        assert_eq!(posts, 1);
    }

    #[test]
    fn list_projects_sorts_and_skips_trash() {
        let fake = Fake::new();
        let client = NotionClient::new(&fake);
        let list = client.list_projects(&cfg()).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Atlas");
        assert_eq!(list[1].name, "Zed");
    }

    #[test]
    fn schema_check_counts_fields_and_warns_without_blocking() {
        let (time_id, projects_id, _) = ids();
        let time = parse_source(&source(&time_id, time_props(&projects_id))).unwrap();
        let projects = parse_source(&source(&projects_id, project_props())).unwrap();
        let fields = Fields {
            done_status: "Missing".into(),
            ..Fields::default()
        };
        let report = assess(&time, &projects, &fields);
        assert!(report.ok);
        assert!(report.lines.iter().any(|l| l.warn));
        assert!(report.lines.iter().any(|l| l.text.contains("8 champs")));
    }

    #[test]
    fn schema_check_rejects_a_formula_used_as_a_date() {
        let (time_id, projects_id, _) = ids();
        let mut props = time_props(&projects_id);
        props["Start Time"]["type"] = json!("formula");
        let time = parse_source(&source(&time_id, props)).unwrap();
        let projects = parse_source(&source(&projects_id, project_props())).unwrap();
        let report = assess(&time, &projects, &Fields::default());
        assert!(!report.ok);
        assert!(report.lines.iter().any(|l| l.text.contains("formule")));
    }

    #[test]
    fn schema_check_rejects_a_relation_to_another_source() {
        let (time_id, projects_id, other) = ids();
        let time = parse_source(&source(&time_id, time_props(&other))).unwrap();
        let projects = parse_source(&source(&projects_id, project_props())).unwrap();
        let report = assess(&time, &projects, &Fields::default());
        assert!(!report.ok);
        assert!(report.lines.iter().any(|l| l.text.contains("autre base")));
    }

    #[test]
    fn database_link_resolves_to_its_single_source() {
        let fake = Fake::new();
        let client = NotionClient::new(&fake);
        let (_, projects_id, _) = ids();
        let info = client
            .resolve("https://www.notion.so/db-0000000000004000800000000000000c")
            .unwrap();
        assert_eq!(info.id, projects_id);
    }

    #[test]
    fn error_text_never_carries_a_planted_secret() {
        for err in [
            NotionError::Offline,
            NotionError::Unauthorized,
            NotionError::Forbidden,
            NotionError::NotFound,
            NotionError::RateLimited,
            NotionError::BadRef,
            NotionError::NotABase,
            NotionError::ManySources,
            NotionError::Api(400),
        ] {
            let text = err.text();
            assert!(!text.contains("ntn_"));
            assert!(!text.contains("secret_"));
            assert!(!text.contains("Bearer"));
        }
    }

    #[test]
    fn only_notion_https_urls_are_remembered() {
        assert!(notion_https("https://www.notion.so/Atlas"));
        assert!(notion_https("https://app.notion.com/p/abc"));
        assert!(!notion_https("http://www.notion.so/Atlas"));
        assert!(!notion_https("https://user:pw@www.notion.so/Atlas"));
        assert!(!notion_https("https://notion.so.evil.com/Atlas"));
        assert_eq!(
            remembered_url("https://evil.com/0000000000004000800000000000000a", ""),
            ""
        );
        assert_eq!(
            remembered_url("https://www.notion.so/Suivi?pvs=1", ""),
            "https://www.notion.so/Suivi"
        );
    }

    #[test]
    fn check_reads_both_sources_and_lists_projects() {
        let fake = Fake::new();
        let client = NotionClient::new(&fake);
        let (time_id, projects_id, _) = ids();
        let draft = Draft {
            time_input: time_id,
            projects_input: projects_id,
            people: vec![Person {
                name: "Ada".into(),
                id: "00000000-0000-4000-8000-000000000001".into(),
            }],
            fields: Fields::default(),
        };
        let report = client.check(&draft);
        assert!(report.ok, "{:?}", report.lines);
        assert_eq!(report.projects.len(), 2);
        assert!(report
            .lines
            .iter()
            .any(|l| l.text.contains("enregistr") || l.text.contains("champs")));
    }
}
