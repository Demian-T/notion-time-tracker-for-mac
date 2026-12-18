//! Panel chrome for the GPUI PopUp.
//!
//! ## Do not use `window-vibrancy` on the GPUI Metal view
//!
//! `RawWindowHandle::AppKit.ns_view` for GPUI is the **Metal-backed** view.
//! `apply_liquid_glass` / `apply_vibrancy` insert an effect view as a **subview
//! of that Metal view**. Subview layers composite **above** the view’s own
//! Metal layer, so:
//! - solid fills can still read as tints through the frost (blue CTA bar),
//! - glyphs disappear → blank panel (Demian cutover QA screenshot).
//!
//! GPUI’s own `WindowBackgroundAppearance::Blurred` attaches
//! `NSVisualEffectView` to the **window `contentView`**, ordered **Below** the
//! Metal sibling — correct stacking. The panel window uses that appearance
//! (see `ui/panel.rs`); this module only reports the active kind.
//!
//! Liquid Glass / Popover via `window-vibrancy` stays deferred until we can
//! parent the Metal view into `NSGlassEffectView.contentView` (or apply the
//! effect on `contentView` the same way GPUI does).

use gpui::Window;

/// Documented hook after PopUp open. Vibrancy is owned by
/// `WindowBackgroundAppearance::Blurred` on the panel window.
pub fn apply_panel_material(_window: &Window) -> MaterialKind {
    eprintln!(
        "panel material: GpuiBlurred (window-vibrancy skipped — Metal subview overlay blanked text)"
    );
    MaterialKind::GpuiBlurred
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    /// GPUI `WindowBackgroundAppearance::Blurred` on the PopUp.
    GpuiBlurred,
    /// Reserved: Liquid Glass with Metal parented into `contentView`.
    #[allow(dead_code)]
    LiquidGlass,
    /// Reserved: Popover vibrancy applied on window contentView (not Metal view).
    #[allow(dead_code)]
    Popover,
    #[allow(dead_code)]
    None,
}
