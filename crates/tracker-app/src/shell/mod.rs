//! Cap-style tray, hotkey, geometry, power, notifications, material.

pub mod fence;
pub mod geometry;
pub mod hotkey;
pub mod material;
pub mod notify;
pub mod power;
pub mod tray;

pub use geometry::{place_under_tray, primary_work_area, ScreenRect};
pub use hotkey::HotkeyEvent;
pub use tray::TrayEvent;
