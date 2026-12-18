//! Application Support path — must match Tauri’s `app_data_dir` for dual-run.

use std::path::PathBuf;

/// Bundle identifier from `src-tauri/tauri.conf.json`.
pub const BUNDLE_ID: &str = "com.github.demiant.notiontimetracker";

/// `~/Library/Application Support/<BUNDLE_ID>/state.json` parent.
pub fn app_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from(".").join("Application Support"))
        .join(BUNDLE_ID)
}

pub fn state_path() -> PathBuf {
    app_data_dir().join("state.json")
}
