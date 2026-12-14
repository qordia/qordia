//! The state service, which keeps users' documents for their other machines, and the key of those a
//! desk keeps on this one.

use std::sync::Arc;
use std::sync::mpsc::SyncSender;

use qordia_auth::{AccessToken, Entropy, ExposeSecret, SecretStore, SecretString, store_entry};
use qordia_core::hex;
use qordia_manifest::RemoteState;
use qordia_types::state_v1::Capabilities;
use qordia_workspace::{PlatformId, StateStore, StoreError};

/// How the desk syncs with its state services.
pub struct StateSync {
    /// Each service, and what the manifest says of it.
    pub services: Vec<(RemoteState, Arc<dyn StateService>)>,
    /// Hears when a sync is due. [`Runtime::keep_synced`](crate::Runtime::keep_synced) has the other end.
    pub due: SyncSender<()>,
}

/// The `StateService` port: a state service of the desk.
pub trait StateService: Send + Sync {
    /// The service as a store, for the user of `token`, and what it says of itself. This and the
    /// store's calls block.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the service cannot be reached, or refuses the token.
    fn open(&self, token: AccessToken) -> Result<(Box<dyn StateStore>, Capabilities), StoreError>;

    /// Tells `changed` when the service hears of a change to the documents of `desk`, until the
    /// next call with another token, or [`Self::stop`]. Does nothing if it listens with this one
    /// already.
    fn watch(&self, desk: &PlatformId, token: &AccessToken, changed: SyncSender<()>);

    /// Stops listening, and forgets the token.
    fn stop(&self);
}

/// The key that encrypts the documents the desk `desk` keeps on disk, as 64 hexadecimal digits: the
/// one `secrets` holds, or a new one from `entropy`, once `secrets` holds that.
///
/// # Errors
///
/// [`qordia_auth::StoreError`] when `secrets` can neither give a key nor keep one. What is on disk
/// must then stay as it is, as its key may come back.
pub fn store_key(
    desk: &str,
    secrets: &dyn SecretStore,
    entropy: &dyn Entropy,
) -> Result<SecretString, qordia_auth::StoreError> {
    let entry = store_entry(desk);
    let is_key = |key: &SecretString| {
        let key = key.expose_secret();
        key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    if let Some(key) = secrets.load(&entry)?.filter(is_key) {
        return Ok(key);
    }
    let random = entropy.bytes();
    let random = random.map_err(|error| qordia_auth::StoreError(error.to_string()))?;
    let key = hex(&random).into();
    secrets.save(&entry, &key)?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use qordia_auth::fakes::{FakeEntropy, MemorySecrets};

    use super::*;

    #[test]
    fn a_desks_key_is_made_once_and_kept() {
        let (secrets, entropy) = (MemorySecrets::default(), FakeEntropy::default());
        let key = |desk: &str| {
            let key = store_key(desk, &secrets, &entropy).unwrap();
            key.expose_secret().to_owned()
        };
        let trading = key("trading");
        assert_eq!(trading, "01".repeat(32));
        assert_eq!(key("trading"), trading);
        assert_eq!(key("sales"), "02".repeat(32), "each desk has its own");
        for spoilt in ["", "01", &"zz".repeat(32)] {
            let entry = store_entry("trading");
            secrets.save(&entry, &spoilt.to_owned().into()).unwrap();
            assert_eq!(key("trading").len(), 64, "{spoilt}");
            assert_ne!(key("trading"), spoilt);
        }
    }

    #[test]
    fn a_key_that_cannot_be_read_is_not_replaced() {
        let (secrets, entropy) = (MemorySecrets::default(), FakeEntropy::default());
        let key = store_key("trading", &secrets, &entropy).unwrap();
        secrets.hide(true);
        assert!(store_key("trading", &secrets, &entropy).is_err());
        secrets.hide(false);
        let again = store_key("trading", &secrets, &entropy).unwrap();
        assert_eq!(again.expose_secret(), key.expose_secret());
        entropy.dry_up();
        assert!(store_key("sales", &secrets, &entropy).is_err());
    }
}
