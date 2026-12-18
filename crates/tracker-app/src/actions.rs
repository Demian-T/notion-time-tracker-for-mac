//! Global GPUI actions (IPC equivalents from the Tauri shell).

use gpui::actions;

actions!(
    tracker,
    [
        /// Toggle the menu-bar panel (tray click / ⌥⇧M).
        TogglePanel,
        /// Hide the panel (Escape / focus loss).
        DismissPanel,
        /// Open the empty Réglages shell (settings-parity lands later).
        ShowSettings,
        /// Quit the accessory app.
        Quit,
        /// Paste into the focused field (Cmd+V).
        PasteField,
    ]
);
