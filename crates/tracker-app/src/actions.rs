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
        /// Close Réglages and return to the timer.
        CloseSettings,
        /// Quit the accessory app.
        Quit,
        /// Paste into the focused field (Cmd+V).
        PasteField,
        /// Start / stop timer (⌘Enter / primary button).
        ToggleTimer,
        /// Retry offline / failed queue flush.
        FlushQueue,
        /// Open last Notion entry (or Time Tracking URL).
        OpenNotion,
        /// ⌘1–⌘9 project shortcuts.
        SelectProject1,
        SelectProject2,
        SelectProject3,
        SelectProject4,
        SelectProject5,
        SelectProject6,
        SelectProject7,
        SelectProject8,
        SelectProject9,
    ]
);
