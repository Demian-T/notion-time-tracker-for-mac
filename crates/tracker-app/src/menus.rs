//! Application menus (Quit / Réglages / timer). Accessory apps keep these for shortcuts.

use gpui::{Menu, MenuItem, OsAction};

use crate::actions::{
    FlushQueue, OpenNotion, PasteField, Quit, ShowSettings, TogglePanel, ToggleTimer,
};

pub fn app_menus() -> Vec<Menu> {
    vec![
        Menu::new("Notion Time Tracker").items([
            MenuItem::action("Afficher / masquer", TogglePanel),
            MenuItem::action("Début / fin de tâche", ToggleTimer),
            MenuItem::action("Réglages…", ShowSettings),
            MenuItem::separator(),
            MenuItem::action("Réessayer la file", FlushQueue),
            MenuItem::action("Ouvrir dans Notion", OpenNotion),
            MenuItem::separator(),
            MenuItem::action("Quitter", Quit),
        ]),
        Menu::new("Édition").items([MenuItem::os_action("Coller", PasteField, OsAction::Paste)]),
    ]
}
