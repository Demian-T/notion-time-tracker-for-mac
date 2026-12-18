//! Integration token storage.
//!
//! **GPUI shared contract (frozen):** Keychain service `Notion Time Tracker` /
//! account `notion-integration` and the [`SecretStore`] trait methods. Dual-run
//! with Tauri and GPUI cutover require identical names. Auth v1 = internal
//! integration token.

/// Write-only Notion integration token store (Keychain on macOS).
pub trait SecretStore: Send + Sync {
    fn is_set(&self) -> Result<bool, String>;
    fn set(&self, token: &str) -> Result<(), String>;
    fn get(&self) -> Result<Option<String>, String>;
    fn delete(&self) -> Result<(), String>;
}

#[cfg(target_os = "macos")]
pub struct Keychain;

// Frozen Keychain names — do not rename without a migration plan.
#[cfg(target_os = "macos")]
const SERVICE: &str = "Notion Time Tracker";
#[cfg(target_os = "macos")]
const ACCOUNT: &str = "notion-integration";

#[cfg(target_os = "macos")]
impl SecretStore for Keychain {
    fn is_set(&self) -> Result<bool, String> {
        Ok(self.get()?.is_some())
    }

    fn set(&self, token: &str) -> Result<(), String> {
        entry()?
            .set_password(token)
            .map_err(|_| "Trousseau illisible.".to_string())
    }

    fn get(&self) -> Result<Option<String>, String> {
        match entry()?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err("Trousseau illisible.".into()),
        }
    }

    fn delete(&self) -> Result<(), String> {
        match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Trousseau illisible.".into()),
        }
    }
}

#[cfg(target_os = "macos")]
fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|_| "Trousseau illisible.".to_string())
}

#[cfg(not(target_os = "macos"))]
pub struct Unavailable;

#[cfg(not(target_os = "macos"))]
impl SecretStore for Unavailable {
    fn is_set(&self) -> Result<bool, String> {
        Ok(false)
    }

    fn set(&self, _token: &str) -> Result<(), String> {
        Err("Le Trousseau n'est disponible que sur macOS.".into())
    }

    fn get(&self) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn delete(&self) -> Result<(), String> {
        Ok(())
    }
}

pub fn open() -> Box<dyn SecretStore> {
    #[cfg(target_os = "macos")]
    {
        Box::new(Keychain)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Box::new(Unavailable)
    }
}
