//! Panel chrome + empty settings shell (timer/settings parity come later).

mod panel;
mod settings_shell;

pub use panel::{show_panel, toggle_panel, ShellWindows};
pub use settings_shell::SettingsShell;
