//! macOS user notifications — long-run alert + permission request.
//!
//! Replaces the settings stub; same French copy as Tauri `panel::notify_long_run`.

use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_foundation::NSError;
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter,
};

/// Request alert/sound/badge permission (blocks a background thread up to 30s).
pub fn request_permission() -> bool {
    let (tx, rx) = mpsc::channel();
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let options = UNAuthorizationOptions::Alert
        | UNAuthorizationOptions::Sound
        | UNAuthorizationOptions::Badge;
    let block = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        let _ = tx.send(granted.as_bool());
    });
    center.requestAuthorizationWithOptions_completionHandler(options, &block);
    rx.recv_timeout(Duration::from_secs(30)).unwrap_or(false)
}

/// Whether alerts are already authorized (does not prompt). Safe on a worker thread.
pub fn authorization_granted() -> bool {
    let (tx, rx) = mpsc::channel();
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        let settings = unsafe { settings.as_ref() };
        let status = settings.authorizationStatus();
        let granted = status == UNAuthorizationStatus::Authorized
            || status == UNAuthorizationStatus::Provisional
            || status == UNAuthorizationStatus::Ephemeral;
        let _ = tx.send(granted);
    });
    center.getNotificationSettingsWithCompletionHandler(&block);
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

/// 3 h long-run alert (Tauri parity).
pub fn notify_long_run(project: &str) {
    let name: String = project.chars().take(80).collect();
    let body = format!("Le minuteur tourne depuis plus de 3 h sur {name}.");
    let _ = notify_rust::Notification::new()
        .summary("Notion Time Tracker")
        .body(&body)
        .show();
}
