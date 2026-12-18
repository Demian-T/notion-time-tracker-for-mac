//! ⌥⇧M via `global-hotkey` (same family as today's Tauri plugin).

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

#[derive(Debug, Clone, Copy)]
pub enum HotkeyEvent {
    Toggle,
}

/// Register ⌥⇧M. Returns `None` if registration fails (conflict / OS deny).
pub fn install() -> Option<std::sync::mpsc::Receiver<HotkeyEvent>> {
    let manager = GlobalHotKeyManager::new().ok()?;
    let hotkey = HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyM);
    manager.register(hotkey).ok()?;

    let (tx, rx) = std::sync::mpsc::channel();
    // Keep the manager alive for the process lifetime.
    std::mem::forget(manager);

    std::thread::Builder::new()
        .name("ntt-spike-hotkey".into())
        .spawn(move || {
            let receiver = GlobalHotKeyEvent::receiver();
            while let Ok(event) = receiver.recv() {
                if event.state == HotKeyState::Pressed {
                    let _ = tx.send(HotkeyEvent::Toggle);
                }
            }
        })
        .ok()?;

    Some(rx)
}
