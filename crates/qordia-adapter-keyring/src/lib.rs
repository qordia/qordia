//! `SecretStore` on the OS keyring: Credential Manager on Windows, the login keychain on macOS.
//! Elsewhere it keeps nothing, so users sign in at every start.
//!
//! Adapter crate: implements ports and holds no business rules.
#![forbid(unsafe_code)]

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};
use qordia_auth::{ExposeSecret, SecretStore, SecretString, StoreError};

/// What the keyring files Qordia's secrets under.
const SERVICE: &str = "Qordia";

/// Windows would let a secret follow its user to other computers.
const MODIFIERS: &[(&str, &str)] = if cfg!(windows) {
    &[("persistence", "Local")]
} else {
    &[]
};

/// The keyring of the OS user, or none where Qordia knows no keyring of the system's.
#[derive(Debug)]
pub struct OsKeyring {
    store: Option<Arc<CredentialStore>>,
}

impl OsKeyring {
    /// The keyring of this computer.
    ///
    /// # Errors
    ///
    /// When it cannot be opened.
    pub fn new() -> Result<Self, StoreError> {
        let store = store().map_err(|error| failed(&error))?;
        Ok(Self { store })
    }

    fn entry(&self, entry: &str) -> Result<Option<Entry>, StoreError> {
        let Some(store) = &self.store else {
            return Ok(None);
        };
        let modifiers = MODIFIERS.iter().copied().collect();
        Entry::new_in_store_with_modifiers(store, SERVICE, entry, &modifiers)
            .map(Some)
            .map_err(|error| failed(&error))
    }
}

#[cfg(windows)]
fn store() -> keyring_core::Result<Option<Arc<CredentialStore>>> {
    Ok(Some(windows_native_keyring_store::Store::new()?))
}

#[cfg(target_os = "macos")]
fn store() -> keyring_core::Result<Option<Arc<CredentialStore>>> {
    Ok(Some(apple_native_keyring_store::keychain::Store::new()?))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn store() -> keyring_core::Result<Option<Arc<CredentialStore>>> {
    Ok(None)
}

impl SecretStore for OsKeyring {
    fn load(&self, entry: &str) -> Result<Option<SecretString>, StoreError> {
        let Some(entry) = self.entry(entry)? else {
            return Ok(None);
        };
        match entry.get_secret() {
            // One that is not text is not ours. The broker replaces what it cannot read.
            Ok(secret) => Ok(Some(text(secret).into())),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(failed(&error)),
        }
    }

    fn save(&self, entry: &str, secret: &SecretString) -> Result<(), StoreError> {
        let Some(entry) = self.entry(entry)? else {
            return Err(StoreError("this system has no keyring for it".to_owned()));
        };
        let saved = entry.set_secret(secret.expose_secret().as_bytes());
        saved.map_err(|error| failed(&error))
    }

    fn clear(&self, entry: &str) -> Result<(), StoreError> {
        let Some(entry) = self.entry(entry)? else {
            return Ok(());
        };
        match entry.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(failed(&error)),
        }
    }
}

/// The text of `secret`: UTF-8, as the desk keeps it, or UTF-16, as Windows' own tools keep a
/// password, such as `cmdkey` and Credential Manager. Text in UTF-8 holds no NUL, unlike text in
/// UTF-16, so the two cannot be taken for each other.
fn text(secret: Vec<u8>) -> String {
    if !secret.contains(&0) || !secret.len().is_multiple_of(2) {
        return String::from_utf8(secret).unwrap_or_default();
    }
    let (pairs, _) = secret.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().copied().map(u16::from_le_bytes).collect();
    let text = String::from_utf16(&units).unwrap_or_default();
    text.trim_end_matches('\0').to_owned()
}

fn failed(error: &Error) -> StoreError {
    StoreError(error.to_string())
}

// The keychain of a macOS build machine may be locked, and would ask someone to unlock it.
#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn without_a_keyring_nothing_is_kept_and_saving_says_so() {
        let keyring = OsKeyring::new().unwrap();
        assert!(keyring.save("test", &"secret".to_owned().into()).is_err());
        assert!(keyring.load("test").unwrap().is_none());
        keyring.clear("test").unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_secret_stays_until_it_is_cleared() {
        let keyring = OsKeyring::new().unwrap();
        let entry = format!("test-{}", std::process::id());
        let load = || {
            let secret = keyring.load(&entry).unwrap();
            secret.map(|secret| secret.expose_secret().to_owned())
        };
        assert_eq!(load(), None);
        for secret in ["first", "second"] {
            keyring.save(&entry, &secret.to_owned().into()).unwrap();
            assert_eq!(load().as_deref(), Some(secret));
        }
        keyring.clear(&entry).unwrap();
        keyring.clear(&entry).unwrap();
        assert_eq!(load(), None);
    }

    /// As docs/manifest.md and docs/telemetry.md tell IT to keep the token of a registry and of
    /// a place audit records go to.
    #[cfg(windows)]
    #[test]
    fn a_token_kept_with_cmdkey_reads_as_typed() {
        use qordia_auth::{endpoint_entry, registry_entry};

        let origin = format!("https://test-{}.invalid", std::process::id());
        let cmdkey = |args: &[&str]| {
            let run = std::process::Command::new("cmdkey").args(args).output();
            assert!(run.unwrap().status.success());
        };
        for entry in [registry_entry(&origin), endpoint_entry(&origin)] {
            let target = format!("{entry}.{SERVICE}");
            cmdkey(&[&format!("/generic:{target}"), "/user:token", "/pass:t0ken"]);
            let read = OsKeyring::new().unwrap().load(&entry);
            cmdkey(&[&format!("/delete:{target}")]);
            let read = read.unwrap().map(|token| token.expose_secret().to_owned());
            assert_eq!(read.as_deref(), Some("t0ken"), "{entry}");
        }
    }
}
