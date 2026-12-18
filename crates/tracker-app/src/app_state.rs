//! AppState Entity — Document + shell flags; persists via tracker-core `Store`.

use std::time::Instant;

use gpui::{App, AppContext as _, Context, Entity, SharedString};
use tracker_core::{clock_hm, local_offset_seconds, now_ms, Document, Store};

use crate::paths;
use crate::secrets::{self, SecretStore};

/// Mirrors today’s Tauri `AppState` / `Inner` for the GPUI shell.
/// Fields unused until timer/settings/platform-services parity are intentional.
#[allow(dead_code)]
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
}

#[allow(dead_code)]
impl AppState {
    /// Load `state.json`, reconcile gap, persist if needed.
    pub fn open() -> Self {
        let store = Store::new(paths::state_path());
        let mut doc = match store.load() {
            Ok(doc) => doc,
            Err(_) => {
                let bad = store.path().with_extension("json.bad");
                let _ = std::fs::rename(store.path(), &bad);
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
            flash,
            focus: None,
            hidden_at: Instant::now() - std::time::Duration::from_secs(10),
            shown_at: Instant::now() - std::time::Duration::from_secs(10),
            was_locked: false,
            settings_open: false,
        }
    }

    pub fn install(cx: &mut App) -> Entity<Self> {
        cx.new(|_cx| Self::open())
    }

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

    pub fn status_line(&self) -> SharedString {
        if let Some(flash) = &self.flash {
            return flash.clone().into();
        }
        if self.configured() {
            "Prêt — timer / Réglages à porter.".into()
        } else if self.token_configured() {
            "Bases manquantes — ouvrez Réglages.".into()
        } else {
            "Pas de jeton — Réglages (shell vide).".into()
        }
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

    pub fn clear_flash(&mut self, cx: &mut Context<Self>) {
        self.flash = None;
        cx.notify();
    }
}
