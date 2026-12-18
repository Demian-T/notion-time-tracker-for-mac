//! Cap-style tray, hotkey, and geometry (Phase 0 → product shell).

pub mod geometry;
pub mod hotkey;
pub mod power;
pub mod tray;

pub use geometry::{place_under_tray, primary_work_area, ScreenRect};
pub use hotkey::HotkeyEvent;
pub use tray::TrayEvent;
