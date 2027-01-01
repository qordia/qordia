//! The secrets that say which app a program on the bridge is: fresh for each run of the desk, and
//! kept only as their hashes, so nothing the desk holds in memory gives one away.

use std::collections::BTreeMap;

use qordia_auth::{Entropy, NoEntropy, random_secret};
use qordia_core::{AppId, InstanceId, Limit};
use sha2::{Digest as _, Sha256};

/// A secret's SHA-256.
pub(crate) type Hash = [u8; 32];

/// What a program is that has a secret of the desk's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Holder {
    /// Its app or extension.
    pub(crate) app: AppId,
    /// The instance of a native app that the desk started it as, if it did. It may join more than once.
    pub(crate) instance: Option<InstanceId>,
}

/// The apps' secrets, by hash.
#[derive(Debug, Default)]
pub(crate) struct Secrets {
    by_hash: BTreeMap<Hash, AppId>,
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
            let secret = random_secret(entropy)?;
            secrets.by_hash.insert(hash(&secret), app.clone());
            given.insert(app.to_string(), secret);
        }
        Ok((secrets, given))
    }

    /// The app whose secret `secret` is. Each program that joins with it is another instance.
    pub(crate) fn holder(&self, secret: &str) -> Option<Holder> {
        let app = self.by_hash.get(&hash(secret))?.clone();
        Some(Holder {
            app,
            instance: None,
        })
    }
}

pub(crate) fn hash(secret: &str) -> Hash {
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
        let holder = |secret: &str| secrets.holder(secret).map(|it| it.app);
        assert_eq!(holder(prices).as_ref(), Some(&apps[0]));
        assert_eq!(holder(&given["risk"]).as_ref(), Some(&apps[1]));
        assert_eq!(secrets.holder("guess"), None);
        let (again, _) = Secrets::new(&apps, &entropy).unwrap();
        assert_eq!(again.holder(prices), None, "fresh each run");
        entropy.dry_up();
        assert_eq!(Secrets::new(&apps, &entropy).unwrap_err(), NoEntropy);
    }
}
