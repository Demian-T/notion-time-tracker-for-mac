//! Panel placement under the tray button with work-area clamp.
//!
//! Ports the Tauri `panel::place` logic: center under icon, 4px gap, clamp to
//! `NSScreen.visibleFrame` (menu bar / Dock / notch).

use gpui::{point, px, size, Bounds, Pixels};
use objc2_app_kit::NSScreen;
use objc2_foundation::MainThreadMarker;

#[derive(Debug, Clone, Copy, Default)]
pub struct ScreenRect {
    /// AppKit screen coords: origin bottom-left of the global display space.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct WorkArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn primary_work_area() -> WorkArea {
    let Some(mtm) = MainThreadMarker::new() else {
        return WorkArea {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
    };
    let screen = NSScreen::mainScreen(mtm).or_else(|| NSScreen::screens(mtm).into_iter().next());
    let Some(screen) = screen else {
        return WorkArea {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
    };
    let visible = screen.visibleFrame();
    WorkArea {
        x: visible.origin.x,
        y: visible.origin.y,
        width: visible.size.width,
        height: visible.size.height,
    }
}

fn work_area_containing(rect: ScreenRect) -> WorkArea {
    let Some(mtm) = MainThreadMarker::new() else {
        return primary_work_area();
    };
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    for screen in NSScreen::screens(mtm) {
        let frame = screen.frame();
        if cx >= frame.origin.x
            && cx < frame.origin.x + frame.size.width
            && cy >= frame.origin.y
            && cy < frame.origin.y + frame.size.height
        {
            let visible = screen.visibleFrame();
            return WorkArea {
                x: visible.origin.x,
                y: visible.origin.y,
                width: visible.size.width,
                height: visible.size.height,
            };
        }
    }
    primary_work_area()
}

fn global_screen_top() -> f64 {
    let Some(mtm) = MainThreadMarker::new() else {
        return 900.0;
    };
    NSScreen::screens(mtm)
        .into_iter()
        .map(|s| {
            let frame = s.frame();
            frame.origin.y + frame.size.height
        })
        .fold(0.0_f64, f64::max)
}

/// Place a logical-size panel under the tray button, clamped to the work area.
///
/// Returns GPUI bounds in **top-left** screen coordinates (GPUI convention).
pub fn place_under_tray(button: ScreenRect, panel_w: f32, panel_h: f32) -> Bounds<Pixels> {
    let work = work_area_containing(button);
    let margin = 8.0_f64;
    let gap = 4.0_f64;
    let flip_height = global_screen_top().max(work.y + work.height);

    let panel_w = f64::from(panel_w);
    let panel_h = f64::from(panel_h);

    // AppKit: hang just under the button (button.y is the bottom of the icon).
    let mut appkit_x = button.x + button.width / 2.0 - panel_w / 2.0;
    let mut appkit_y = button.y - gap - panel_h;

    let max_x = work.x + work.width - panel_w - margin;
    appkit_x = appkit_x.clamp(work.x + margin, max_x.max(work.x + margin));
    let min_y = work.y + margin;
    if appkit_y < min_y {
        appkit_y = min_y;
    }

    // GPUI top-left Y = flip_height - (appkit_y + height)
    let gpui_x = appkit_x;
    let gpui_y = flip_height - (appkit_y + panel_h);

    Bounds::new(
        point(px(gpui_x as f32), px(gpui_y as f32)),
        size(px(panel_w as f32), px(panel_h as f32)),
    )
}
