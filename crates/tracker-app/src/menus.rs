//! Application menus (Quit / Réglages). Accessory apps keep these for shortcuts.

use gpui::{Menu, MenuItem, OsAction};

use crate::actions::{PasteField, Quit, ShowSettings, TogglePanel};

pub fn app_menus() -> Vec<Menu> {
    vec![
        Menu::new("Notion Time Tracker").items([
            MenuItem::action("Afficher / masquer", TogglePanel),
            MenuItem::action("Réglages…", ShowSettings),
            MenuItem::separator(),
            MenuItem::action("Quitter", Quit),
        ]),
        Menu::new("Édition").items([MenuItem::os_action("Coller", PasteField, OsAction::Paste)]),
    ]
}
