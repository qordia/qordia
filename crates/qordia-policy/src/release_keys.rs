//! The keys trusted to sign releases of the runtime, as `packages/cli/runtime-keys.json` holds them:
//! a JSON Web Key Set, where a retired key lists, in `qordia.signed`, the versions it signed, the
//! only ones it is still trusted for (ADR 0022).

use std::collections::BTreeSet;

use qordia_core::Limit;
use semver::Version;
use serde_json::{Map, Value};

use crate::jws::SigningKey;

/// The member of a retired key that lists the versions of the runtime it signed.
const SIGNED: &str = "qordia.signed";

/// The keys of the JSON Web Key Set `raw` that sign `version`: each that is not retired, and each
/// retired one that signed it. A key listed twice could be retired in one entry and not the other,
/// so the set is refused.
pub(crate) fn key_set(raw: &str, version: &Version) -> Result<Vec<SigningKey>, String> {
    let set: Option<Map<String, Value>> = serde_json::from_str(raw).ok();
    let keys = set
        .as_ref()
        .and_then(|set| set.get("keys"))
        .and_then(Value::as_array);
    let keys = keys.ok_or("the keys trusted here are not a JSON Web Key Set")?;
    Limit::PolicyEntries
        .check(keys.len())
        .map_err(|_| format!("over {} keys are trusted here", Limit::PolicyEntries.max()))?;
    let mut kids = BTreeSet::new();
    let mut signing = Vec::with_capacity(keys.len());
    for key in keys {
        let kid = key.get("kid").and_then(Value::as_str).unwrap_or_default();
        if !kids.insert(kid) {
            return Err(format!("the key {kid} is trusted here twice"));
        }
        if signs(key, version)? {
            let parsed = SigningKey::parse(&key.to_string());
            signing.push(parsed.map_err(|why| format!("a key trusted here: {why}"))?);
        }
    }
    Ok(signing)
}

/// Whether `key` signs `version`: any version, or once it is retired, only those it lists.
fn signs(key: &Value, version: &Version) -> Result<bool, String> {
    let Some(signed) = key.get(SIGNED) else {
        return Ok(true);
    };
    let most = Limit::RuntimeVersions;
    let listed = signed
        .as_array()
        .filter(|listed| most.check(listed.len()).is_ok());
    let listed = listed.ok_or_else(|| {
        let most = most.max();
        format!("a key trusted here has a {SIGNED} that is not a list of at most {most} versions")
    })?;
    let mut signs = false;
    for raw in listed {
        let parsed = raw.as_str().and_then(|raw| Version::parse(raw).ok());
        let parsed = parsed
            .ok_or_else(|| format!("a key trusted here lists {raw} in {SIGNED}, not a version"))?;
        signs |= parsed == *version;
    }
    Ok(signs)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fakes::Signer;
    use crate::release::{ReleaseRefusal, verify_release};

    fn signer(kid: &str, seed: u8) -> Signer {
        Signer::new(kid, seed).unwrap()
    }

    fn jwk(signer: &Signer) -> Value {
        serde_json::from_str(&signer.public_key()).unwrap()
    }

    /// The key set of `retired`, which signed the versions `signed`, and `next`.
    fn keys(retired: &Signer, signed: &Value, next: &Signer) -> String {
        let mut retired = jwk(retired);
        retired[SIGNED] = signed.clone();
        json!({ "keys": [retired, jwk(next)] }).to_string()
    }

    fn kids(raw: &str, version: &str) -> Vec<String> {
        let version = Version::parse(version).unwrap();
        let keys = key_set(raw, &version).unwrap();
        keys.into_iter().map(|key| key.kid).collect()
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_retired_key_signs_only_the_versions_it_lists() {
        let (old, next) = (signer("release-1", 1), signer("release-2", 2));
        let raw = keys(&old, &json!(["0.1.0-rc.0", "0.1.0-rc.1"]), &next);
        assert_eq!(kids(&raw, "0.1.0-rc.1"), ["release-1", "release-2"]);
        for unlisted in [
            "0.1.0-beta.1",
            "0.1.0-rc.1.1",
            "0.0.9",
            "0.1.0-rc.2",
            "1.0.0",
        ] {
            assert_eq!(kids(&raw, unlisted), ["release-2"], "{unlisted}");
        }
        let too_many = Value::from(vec!["1.0.0"; Limit::RuntimeVersions.max() + 1]);
        for (signed, why) in [
            (json!("0.1.0"), "that is not a list of at most 256 versions"),
            (too_many, "that is not a list of at most 256 versions"),
            (
                json!(["0.1"]),
                "lists \"0.1\" in qordia.signed, not a version",
            ),
            (json!([2]), "lists 2 in qordia.signed, not a version"),
        ] {
            let raw = keys(&old, &signed, &next);
            let refused = key_set(&raw, &Version::new(0, 1, 0)).unwrap_err();
            assert!(refused.ends_with(why), "{refused}");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_key_listed_twice_is_refused() {
        let old = signer("release-1", 1);
        let raw = keys(&old, &json!(["0.1.0"]), &old);
        let refused = key_set(&raw, &Version::new(0, 2, 0)).unwrap_err();
        assert_eq!(refused, "the key release-1 is trusted here twice");
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_retired_key_signs_no_release_it_does_not_list() {
        let (old, next) = (signer("release-1", 1), signer("release-2", 2));
        let raw = keys(&old, &json!(["0.1.0"]), &next);
        let statement = br#"{"version":"0.1.1","platforms":{}}"#;
        let signature = old.sign_release(statement, "0.1.1");
        let version = Version::new(0, 1, 1);
        let refused = verify_release(statement, &signature, &raw, &version, "win32-x64");
        let why = "its signature is by the key release-1, which is not trusted here";
        assert_eq!(
            refused.unwrap_err(),
            ReleaseRefusal::Unknown(why.to_owned())
        );
    }
}
