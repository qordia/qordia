//! The keys that a desk signs in to its agents' models and MCP servers with, as `qordia key` keeps and
//! forgets them.

use qordia_auth::{ExposeSecret as _, SecretStore, SecretString, StoreError, agent_entry};
use qordia_core::Limit;
use qordia_manifest::{EndpointAuth, Manifest};

/// Why a key is not kept or forgotten.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    /// The desk has no endpoint with this id.
    #[error(
        "the desk has no endpoint `{0}` in `agents.endpoints`, or machine policy leaves it out"
    )]
    NoEndpoint(String),
    /// The desk signs in to the endpoint with this id in another way.
    #[error("the desk signs in to `{0}` without a key, as its `auth.type` is not `key`")]
    NoKeyThere(String),
    /// What was given can be no key.
    #[error("a key is one line of ASCII letters, digits and signs, at most {} of them", Limit::EndpointKeyLength.max())]
    NotAKey,
    /// The computer's keyring failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Keeps `key` in `secrets` for the endpoint `id` of `manifest`. Returns what to tell the user, which
/// names the key's entry.
///
/// # Errors
///
/// [`KeyError`] when the desk signs in to no such endpoint with a key, or this one cannot be kept.
pub fn keep_key(
    manifest: &Manifest,
    id: &str,
    key: &SecretString,
    secrets: &impl SecretStore,
) -> Result<String, KeyError> {
    let entry = entry_of(manifest, id)?;
    let key = key.expose_secret().trim();
    let fits = Limit::EndpointKeyLength.check(key.len()).is_ok();
    if !fits || key.is_empty() || !key.bytes().all(|b| matches!(b, b' '..=b'~')) {
        return Err(KeyError::NotAKey);
    }
    secrets.save(&entry, &key.into())?;
    Ok(format!(
        "The desk signs in to `{id}` with this key, kept as `{entry}`."
    ))
}

/// Forgets the key of the endpoint `id` of `manifest` in `secrets`. Returns what to tell the user.
///
/// # Errors
///
/// [`KeyError`] when the desk signs in to no such endpoint with a key, or `secrets` fails.
pub fn forget_key(
    manifest: &Manifest,
    id: &str,
    secrets: &impl SecretStore,
) -> Result<String, KeyError> {
    let entry = entry_of(manifest, id)?;
    secrets.clear(&entry)?;
    Ok(format!(
        "The desk has no key for `{id}` any more: `{entry}` is gone."
    ))
}

/// The entry of the key that the desk of `manifest` signs in to its endpoint `id` with.
fn entry_of(manifest: &Manifest, id: &str) -> Result<String, KeyError> {
    let endpoint = manifest.endpoints().iter().find(|it| it.id == id);
    let endpoint = endpoint.ok_or_else(|| KeyError::NoEndpoint(id.to_owned()))?;
    if !matches!(endpoint.auth, EndpointAuth::Key(_)) {
        return Err(KeyError::NoKeyThere(id.to_owned()));
    }
    Ok(agent_entry(manifest.desk_id(), &endpoint.url))
}

#[cfg(test)]
mod tests {
    use qordia_auth::fakes::MemorySecrets;
    use url::Url;

    use super::*;

    const ENTRY: &str = "agent:acme https://api.anthropic.com";

    fn manifest() -> Manifest {
        let json = br#"{ "platform": { "id": "acme", "name": "Acme" }, "apps": [],
            "agents": { "endpoints": [
                { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/",
                  "auth": { "type": "key" } },
                { "id": "open", "kind": "model", "url": "https://open.example/", "auth": { "type": "none" } }
            ] } }"#;
        let location = Url::parse("file:///C:/desk/qordia.json").unwrap();
        qordia_manifest::parse(json, &location).unwrap()
    }

    fn keep(secrets: &MemorySecrets, id: &str, key: &str) -> Result<String, KeyError> {
        keep_key(&manifest(), id, &key.into(), secrets)
    }

    #[test]
    fn a_key_is_kept_until_it_is_removed() {
        let secrets = MemorySecrets::default();
        let kept = || {
            let key = secrets.load(ENTRY).unwrap();
            key.map(|key| key.expose_secret().to_owned())
        };
        let told = keep(&secrets, "claude", " sk-1\r\n").unwrap();
        assert!(told.contains(ENTRY) && !told.contains("sk-1"), "{told}");
        assert_eq!(kept().as_deref(), Some("sk-1"));
        forget_key(&manifest(), "claude", &secrets).unwrap();
        assert_eq!(kept(), None);
    }

    #[test]
    fn only_a_key_that_the_desk_can_use_is_kept() {
        let secrets = MemorySecrets::default();
        let refused = |id, key| keep(&secrets, id, key).unwrap_err();
        assert_eq!(refused("gpt", "k"), KeyError::NoEndpoint("gpt".to_owned()));
        assert_eq!(
            refused("open", "k"),
            KeyError::NoKeyThere("open".to_owned())
        );
        let most = "k".repeat(Limit::EndpointKeyLength.max());
        for none in ["", " \n", "two\nlines", "schlüssel", &format!("{most}k")] {
            assert_eq!(refused("claude", none), KeyError::NotAKey, "{none:?}");
        }
        assert_eq!(secrets.load(ENTRY).unwrap().map(|_| ()), None);
        keep(&secrets, "claude", &most).unwrap();
    }
}
