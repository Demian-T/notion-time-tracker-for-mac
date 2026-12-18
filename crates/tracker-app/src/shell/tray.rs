//! Cap-style AppKit `NSStatusItem` bridge.
//!
//! Left-click posts the button's **screen** rect into a channel. Never touch
//! GPUI `App` from the AppKit action — Cap's nested-run-loop rule.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::App;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, AllocAnyThread, MainThreadOnly};
use objc2_app_kit::{NSImage, NSStatusBar, NSStatusItem, NSVariableStatusItemLength};
use objc2_foundation::{MainThreadMarker, NSData, NSString};

use super::geometry::ScreenRect;

#[derive(Debug, Clone, Copy)]
pub enum TrayEvent {
    LeftClick { button: ScreenRect },
}

thread_local! {
    static TRAY_TX: RefCell<Option<std::sync::mpsc::Sender<TrayEvent>>> = const { RefCell::new(None) };
    static STATUS_ITEM: RefCell<Option<Retained<NSStatusItem>>> = const { RefCell::new(None) };
    static TARGET: RefCell<Option<Retained<TrayTarget>>> = const { RefCell::new(None) };
}

static TRAY_RUNNING: AtomicBool = AtomicBool::new(false);

define_class!(
    // SAFETY: NSObject subclass with no ivars; MainThreadOnly matches AppKit.
    #[unsafe(super(objc2::runtime::NSObject))]
    #[name = "NttTrayTarget"]
    #[thread_kind = MainThreadOnly]
    pub struct TrayTarget;

    impl TrayTarget {
        /// Fires on the AppKit main thread. Only posts to the channel.
        #[unsafe(method(nttTrayClicked:))]
        fn tray_clicked(&self, _sender: Option<&AnyObject>) {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let rect = STATUS_ITEM.with(|item| {
                let item = item.borrow();
                let Some(item) = item.as_ref() else {
                    return ScreenRect::default();
                };
                button_screen_rect(item, mtm)
            });
            TRAY_TX.with(|tx| {
                if let Some(tx) = tx.borrow().as_ref() {
                    let _ = tx.send(TrayEvent::LeftClick { button: rect });
                }
            });
        }
    }
);

/// Install the status item. Returns the receiver for left-click events.
pub fn install(_cx: &mut App) -> Option<std::sync::mpsc::Receiver<TrayEvent>> {
    let mtm = MainThreadMarker::new()?;
    let (tx, rx) = std::sync::mpsc::channel();
    TRAY_TX.with(|cell| *cell.borrow_mut() = Some(tx));

    let status_item =
        NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    let target: Retained<TrayTarget> = unsafe { msg_send![TrayTarget::alloc(mtm), init] };

    if let Some(button) = status_item.button(mtm) {
        if let Some(image) = template_image(include_bytes!("../../resources/tray-idle.png")) {
            button.setImage(Some(&image));
        }
        button.setTitle(&NSString::from_str(""));
        unsafe {
            let _: () = msg_send![
                &*button,
                setToolTip: &*NSString::from_str("Notion Time Tracker (⌥⇧M)")
            ];
            // msg_send avoids ProtocolObject vs AnyObject friction on setTarget.
            let _: () = msg_send![&*button, setTarget: &*target];
            let _: () = msg_send![&*button, setAction: sel!(nttTrayClicked:)];
        }
    }

    STATUS_ITEM.with(|cell| *cell.borrow_mut() = Some(status_item));
    TARGET.with(|cell| *cell.borrow_mut() = Some(target));
    Some(rx)
}

/// Update templated icon, title clock, and tooltip (main thread).
pub fn update(running: bool, title: Option<&str>, tip: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    STATUS_ITEM.with(|cell| {
        let item = cell.borrow();
        let Some(item) = item.as_ref() else {
            return;
        };
        let Some(button) = item.button(mtm) else {
            return;
        };

        if TRAY_RUNNING.swap(running, Ordering::Relaxed) != running {
            let bytes: &[u8] = if running {
                include_bytes!("../../resources/tray-run.png")
            } else {
                include_bytes!("../../resources/tray-idle.png")
            };
            if let Some(image) = template_image(bytes) {
                button.setImage(Some(&image));
            }
        }

        button.setTitle(&NSString::from_str(title.unwrap_or("")));
        unsafe {
            let _: () = msg_send![&*button, setToolTip: &*NSString::from_str(tip)];
        }
    });
}

fn template_image(png: &[u8]) -> Option<Retained<NSImage>> {
    let data = NSData::with_bytes(png);
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    image.setTemplate(true);
    let size = image.size();
    if size.height > 0.0 {
        let height = 18.0;
        let width = size.width * (height / size.height);
        image.setSize(objc2_foundation::NSSize::new(width, height));
    }
    Some(image)
}

fn button_screen_rect(item: &NSStatusItem, mtm: MainThreadMarker) -> ScreenRect {
    let Some(button) = item.button(mtm) else {
        return ScreenRect::default();
    };
    let bounds = button.bounds();
    let in_window = button.convertRect_toView(bounds, None);
    let Some(window) = button.window() else {
        return ScreenRect {
            x: in_window.origin.x,
            y: in_window.origin.y,
            width: in_window.size.width,
            height: in_window.size.height,
        };
    };
    let screen = window.convertRectToScreen(in_window);
    ScreenRect {
        x: screen.origin.x,
        y: screen.origin.y,
        width: screen.size.width,
        height: screen.size.height,
    }
}
