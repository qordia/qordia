//! The secrets that say which app a program on the bridge is: fresh for each run of the desk, and
//! kept only as their hashes, so nothing the desk holds in memory gives one away.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use qordia_auth::{Entropy, NoEntropy};
use qordia_core::{AppId, Limit};
use sha2::{Digest as _, Sha256};

/// The apps' secrets, by hash.
#[derive(Debug, Default)]
pub(crate) struct Secrets {
    by_hash: BTreeMap<[u8; 32], AppId>,
}

impl Secrets {
    /// A fresh secret from `entropy` for each of `apps`, at most [`Limit::Apps`] of them, and those
    /// secrets to give the apps: each, in base64url, by app id.
    pub(crate) fn new(
        apps: &[AppId],
        entropy: &dyn Entropy,
    ) -> Result<(Self, BTreeMap<String, String>), NoEntropy> {
        let mut secrets = Self::default();
        let mut given = BTreeMap::new();
        for app in apps.iter().take(Limit::Apps.max()) {
            let secret = URL_SAFE_NO_PAD.encode(entropy.bytes()?);
            secrets.by_hash.insert(hash(&secret), app.clone());
            given.insert(app.to_string(), secret);
        }
        Ok((secrets, given))
    }

    /// The app whose secret `secret` is.
    pub(crate) fn holder(&self, secret: &str) -> Option<&AppId> {
        self.by_hash.get(&hash(secret))
    }
}

fn hash(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use qordia_auth::fakes::FakeEntropy;

    use super::*;

    #[test]
    fn each_app_has_a_secret_of_its_own_that_only_it_holds() {
        let apps = [
            AppId::parse("prices").unwrap(),
            AppId::parse("risk").unwrap(),
        ];
        let entropy = FakeEntropy::default();
        let (secrets, given) = Secrets::new(&apps, &entropy).unwrap();
        let prices = &given["prices"];
        assert_eq!(prices.len(), 43, "32 bytes in base64url");
        assert_ne!(prices, &given["risk"]);
        assert_eq!(secrets.holder(prices), Some(&apps[0]));
        assert_eq!(secrets.holder(&given["risk"]), Some(&apps[1]));
        assert_eq!(secrets.holder("guess"), None);
        let (again, _) = Secrets::new(&apps, &entropy).unwrap();
        assert_eq!(again.holder(prices), None, "fresh each run");
        entropy.dry_up();
        assert_eq!(Secrets::new(&apps, &entropy).unwrap_err(), NoEntropy);
    }
}
