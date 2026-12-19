//! Writing policy into the registry, as the MSI's `POLICYFILE` does, in place of what is there.

use qordia_types::policy_settings::{Kind, SETTINGS};
use serde_json::{Map, Value};
use windows_registry::{Key, Transaction};

use super::{found, root};
use crate::Hive;

/// Writes `settings`, which policy reads with no issue, under `key` in `hive`, in place of what is
/// there, so that [`super::read`] reads them back. A setting that cannot be stored refuses them all
/// before anything changes. The write is one registry transaction: until it is done, and if it
/// fails, the registry holds what was there.
pub(crate) fn write(hive: Hive, key: &str, settings: &Map<String, Value>) -> Result<(), String> {
    let mut writes = Vec::with_capacity(SETTINGS.len());
    for (name, kind) in SETTINGS {
        if let Some(value) = settings.get(name) {
            writes.push((
                name,
                stored(kind, value).map_err(|why| format!("{name}: {why}"))?,
            ));
        }
    }
    let transaction = Transaction::new().map_err(|error| format!("cannot write {key}: {error}"))?;
    let written = emptied(hive, key, &transaction).and_then(|policy| {
        for (name, value) in &writes {
            put(&policy, name, value)?;
        }
        Ok(())
    });
    written
        .and_then(|()| transaction.commit())
        .map_err(|error| format!("cannot write {key}: {error}"))
}

/// `key` in `hive`, made or emptied in `transaction`.
fn emptied(hive: Hive, key: &str, transaction: &Transaction) -> windows_result::Result<Key> {
    let mut options = root(hive).options();
    let policy = options
        .read()
        .write()
        .create()
        .transaction(transaction)
        .open(key)?;
    found(policy.remove_tree(""))?;
    Ok(policy)
}

/// A setting as the registry keeps it.
enum Stored<'a> {
    Dword(u32),
    Text(&'a str),
    /// A list: its entries, and the DWORD that marks it set.
    List(Vec<&'a str>),
}

/// How the registry keeps `value`, a setting of `kind`.
fn stored(kind: Kind, value: &Value) -> Result<Stored<'_>, &'static str> {
    match (kind, value) {
        (Kind::Flag, Value::Bool(set)) => Ok(Stored::Dword(u32::from(*set))),
        (Kind::Text, Value::String(text)) => Ok(Stored::Text(text)),
        (Kind::Number { .. }, Value::Number(number)) => number
            .as_u64()
            .and_then(|number| u32::try_from(number).ok())
            .map(Stored::Dword)
            .ok_or("is no DWORD"),
        (Kind::List, Value::Array(entries)) => entries
            .iter()
            .map(|entry| entry.as_str().ok_or("has an entry that is not a string"))
            .collect::<Result<_, _>>()
            .map(Stored::List),
        _ => Err("is not of its kind"),
    }
}

/// Writes the setting `name` as `value`.
fn put(policy: &Key, name: &str, value: &Stored<'_>) -> windows_result::Result<()> {
    match value {
        Stored::Dword(number) => policy.set_u32(name, *number),
        Stored::Text(text) => policy.set_string(name, text),
        Stored::List(entries) => {
            let list = policy.create(name)?;
            for (place, entry) in (1_usize..).zip(entries) {
                list.set_string(place.to_string(), entry)?;
            }
            policy.set_u32(name, 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::tests::Scratch;

    #[test]
    fn what_is_written_is_read_back_in_place_of_what_was_there() {
        let scratch = Scratch::new();
        scratch.key().set_u32("DevToolsEnabled", 1).unwrap();
        scratch.key().create(r"AllowedModules\deeper").unwrap();
        let settings = json!({
            "RequireSignedManifest": true,
            "RequireModuleIntegrity": false,
            "AllowedRuntimeVersions": ">=0.4",
            "OfflineGraceMinutes": 480,
            "AllowedManifestUrls": ["https://a.example/", "https://b.example/"],
            "AllowedModules": [],
        });
        let Value::Object(map) = &settings else {
            unreachable!()
        };
        write(Hive::User, &scratch.0, map).unwrap();
        assert_eq!(scratch.read(), Some(settings.clone()));
        assert!(scratch.key().open(r"AllowedModules\deeper").is_err());

        for (wrong, why) in [
            (
                json!({ "DevToolsEnabled": "yes" }),
                "DevToolsEnabled: is not of its kind",
            ),
            (
                json!({ "OfflineGraceMinutes": -1 }),
                "OfflineGraceMinutes: is no DWORD",
            ),
        ] {
            let error = write(Hive::User, &scratch.0, wrong.as_object().unwrap()).unwrap_err();
            assert_eq!(error, why);
            assert_eq!(scratch.read(), Some(settings.clone()), "{why}");
        }
    }

    #[test]
    fn what_was_there_stays_until_the_write_is_done() {
        let scratch = Scratch::new();
        scratch.key().set_u32("DevToolsEnabled", 1).unwrap();
        let before = scratch.read();
        let transaction = Transaction::new().unwrap();
        let policy = emptied(Hive::User, &scratch.0, &transaction).unwrap();
        put(&policy, "OfflineGraceMinutes", &Stored::Dword(5)).unwrap();
        assert_eq!(scratch.read(), before);
        // As when a write fails, or the installer ends, before the transaction commits.
        drop((policy, transaction));
        assert_eq!(scratch.read(), before);
    }

    #[test]
    fn a_key_that_was_not_there_is_made() {
        let scratch = Scratch::new();
        let settings = json!({ "UpdateMode": "managed" });
        write(Hive::User, &scratch.0, settings.as_object().unwrap()).unwrap();
        assert_eq!(scratch.read(), Some(settings));
    }
}
