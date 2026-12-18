//! Panel chrome, timer parity, Réglages + wizard.

mod panel;
mod settings;
mod text_field;
mod timer;

pub use panel::{show_panel, toggle_panel, ShellWindows};
pub use settings::SettingsShell;
pub use text_field::text_field_bindings;
