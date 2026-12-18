//! Liquid Glass / Popover panel material (product bar — not Blurred-only).
//!
//! Mirrors Tauri `Effect::LiquidGlassRegular` + `Effect::Popover` fallback with
//! 14px corner radius via `window-vibrancy` (same family as Tauri's effects).

use gpui::Window;
use raw_window_handle::HasWindowHandle;
use window_vibrancy::{
    apply_liquid_glass, apply_vibrancy, LiquidGlassOptions, NSGlassEffectViewStyle,
    NSVisualEffectMaterial, NSVisualEffectState,
};

const CORNER_RADIUS: f64 = 14.0;

/// Apply product chrome: Liquid Glass on macOS 26+, else Popover vibrancy.
///
/// Call after the PopUp is open, with a transparent (non-Blurred) GPUI background
/// so this material is the only frosted layer.
pub fn apply_panel_material(window: &Window) -> MaterialKind {
    // Prefer Liquid Glass when AppKit exposes it (macOS 26+).
    let glass = LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular).radius(CORNER_RADIUS);
    if apply_liquid_glass(window, glass).is_ok() {
        return MaterialKind::LiquidGlass;
    }

    // Popover vibrancy — same semantic material as Tauri's fallback.
    match apply_vibrancy(
        window,
        NSVisualEffectMaterial::Popover,
        Some(NSVisualEffectState::Active),
        Some(CORNER_RADIUS),
    ) {
        Ok(()) => MaterialKind::Popover,
        Err(err) => {
            eprintln!("panel material: Popover vibrancy failed ({err}); leaving transparent");
            MaterialKind::None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    LiquidGlass,
    Popover,
    None,
}

/// True when the window handle is AppKit (macOS PopUp path).
#[allow(dead_code)]
pub fn has_appkit_handle(window: &Window) -> bool {
    matches!(
        HasWindowHandle::window_handle(window).map(|h| h.as_raw()),
        Ok(raw_window_handle::RawWindowHandle::AppKit(_))
    )
}
