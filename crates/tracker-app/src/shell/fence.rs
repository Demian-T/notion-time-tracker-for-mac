//! One-process dual-run fence — refuse launch if Tauri (or another GPUI) already owns the shell.

use std::process::Command;

/// Returns a short French reason if another NTT process is already running.
pub fn conflicting_peer() -> Option<String> {
    let self_pid = std::process::id();
    if named_process_running("notion-time-tracker", self_pid) {
        return Some(
            "l'app Tauri (notion-time-tracker) tourne déjà — ne lancez qu'un seul shell (state.json + ⌥⇧M partagés)"
                .into(),
        );
    }
    if named_process_running("tracker-app", self_pid) {
        return Some("un autre tracker-app tourne déjà — un seul processus GPUI à la fois".into());
    }
    None
}

fn named_process_running(name: &str, self_pid: u32) -> bool {
    let Ok(output) = Command::new("pgrep").args(["-x", name]).output() else {
        return false;
    };
    if !output.status.success() && output.stdout.is_empty() {
        return false;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .any(|pid| pid != self_pid)
}
