//! Empty Réglages shell — contracts frozen in docs/gpui-shared-contracts.md.
//! Full form lands in settings-parity.

use gpui::prelude::*;
use gpui::{div, px, Context, SharedString, Window};

use crate::app_state::AppState;

pub struct SettingsShell {
    pub note: SharedString,
}

impl SettingsShell {
    pub fn new(app: &AppState) -> Self {
        let note = if app.token_configured() {
            "Un jeton est dans le Trousseau. (formulaire à porter)"
        } else {
            "Aucun jeton dans le Trousseau. (formulaire à porter)"
        };
        Self { note: note.into() }
    }
}

impl Render for SettingsShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings-shell")
            .key_context("Settings")
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(14.))
                    .child("Réglages"),
            )
            .child(
                div().opacity(0.75).child(
                    "Shell vide — Token / Bases / Personnes / Tester / Enregistrer à porter.",
                ),
            )
            .child(div().opacity(0.7).child(self.note.clone()))
    }
}
