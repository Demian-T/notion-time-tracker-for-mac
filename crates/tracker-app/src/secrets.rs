//! Optional Keychain round-trip with the **existing** Tauri service/account names.
//!
//! Uses a dedicated probe key so we never overwrite the real Notion token.

use gpui::SharedString;
use keyring::Entry;

const SERVICE: &str = "Notion Time Tracker";
const ACCOUNT: &str = "notion-integration";
const SPIKE_ACCOUNT: &str = "notion-integration-gpui-spike";
const SPIKE_VALUE: &str = "gpui-spike-probe-v1";

/// Prove Keychain access under the same service name without clobbering the token.
pub fn round_trip_note() -> SharedString {
    match probe() {
        Ok(note) => note.into(),
        Err(err) => format!("Trousseau: {err}").into(),
    }
}

fn probe() -> Result<String, String> {
    // Confirm the production entry API accepts the locked service/account names.
    let _production =
        Entry::new(SERVICE, ACCOUNT).map_err(|_| "Trousseau illisible.".to_string())?;

    let spike =
        Entry::new(SERVICE, SPIKE_ACCOUNT).map_err(|_| "Trousseau illisible.".to_string())?;
    spike
        .set_password(SPIKE_VALUE)
        .map_err(|_| "Trousseau écriture refusée.".to_string())?;
    let read = spike
        .get_password()
        .map_err(|_| "Trousseau lecture refusée.".to_string())?;
    if read != SPIKE_VALUE {
        return Err("valeur spike incorrecte".into());
    }
    match spike.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(_) => return Err("Trousseau suppression refusée.".into()),
    }

    let token_present = match _production.get_password() {
        Ok(_) => true,
        Err(keyring::Error::NoEntry) => false,
        Err(_) => return Err("Trousseau illisible.".into()),
    };

    Ok(format!(
        "Trousseau OK (service « {SERVICE} » / compte « {ACCOUNT} »{}; spike nettoyé)",
        if token_present {
            ", jeton déjà présent"
        } else {
            ", pas encore de jeton"
        }
    ))
}
