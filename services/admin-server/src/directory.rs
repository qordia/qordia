//! A desk's apps as an FDC3 app directory has them.

use std::collections::BTreeSet;

use qordia_manifest::{App, AppSource, Manifest};
use qordia_permissions::Principal;
use serde_json::{Map, Result, Value};

/// What a manifest and the directory both have of an app. The rest of a manifest's app is for the
/// desk alone.
const FIELDS: [&str; 18] = [
    "appId",
    "title",
    "type",
    "details",
    "version",
    "fdc3Version",
    "tooltip",
    "lang",
    "description",
    "categories",
    "icons",
    "screenshots",
    "contactEmail",
    "supportEmail",
    "moreInfo",
    "publisher",
    "hostManifests",
    "interop",
];

/// What a manifest and the directory both have of an intent that an app handles.
const INTENT_FIELDS: [&str; 4] = ["contexts", "resultType", "displayName", "customConfig"];

/// The apps of `desk` that a user with `roles` has, in its order.
pub(crate) fn applications(desk: &Manifest, roles: &BTreeSet<String>) -> Result<Vec<Value>> {
    let apps = desk.apps().iter();
    let theirs = apps.filter(|app| Principal::App(app).is_for(roles));
    theirs.map(entry).collect()
}

/// The directory's entry of `app`: what FDC3's schema has of it, with whole URLs, as the directory is
/// not where the manifest is.
fn entry(app: &App) -> Result<Value> {
    let mut record = app.record.clone();
    if let AppSource::Remote(url) = &app.source {
        record.details.url = Some(url.to_string());
    }
    record.icons.clone_from(&app.listing.icons);
    record.screenshots.clone_from(&app.listing.screenshots);
    let mut entry = serde_json::to_value(record)?;
    keep(&mut entry, &FIELDS);
    let handled = entry.pointer_mut("/interop/intents/listensFor");
    let handled = handled.and_then(Value::as_object_mut);
    for handler in handled.into_iter().flat_map(Map::values_mut) {
        keep(handler, &INTENT_FIELDS);
    }
    Ok(entry)
}

/// Leaves only `fields` of the object `value`.
fn keep(value: &mut Value, fields: &[&str]) {
    if let Value::Object(object) = value {
        object.retain(|name, _| fields.contains(&name.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_of_a_manifests_app_and_intents_is_for_the_directory_or_the_desk() {
        let desk = [
            "name",
            "customConfig",
            "localizedVersions",
            "window",
            "session",
            "protection",
            "roles",
            "permissions",
            "auth",
            "theme",
            "agent",
            "native",
        ];
        let schema = include_str!("../../../schemas/platform-manifest.v1.json");
        let schema: Value = serde_json::from_str(schema).unwrap();
        for (of, kept, desk) in [
            ("App", &FIELDS[..], &desk[..]),
            ("IntentHandler", &INTENT_FIELDS, &["agent"]),
        ] {
            let fields = schema["definitions"][of]["properties"].as_object();
            let fields: BTreeSet<&str> = fields.unwrap().keys().map(String::as_str).collect();
            assert_eq!(fields, kept.iter().chain(desk).copied().collect(), "{of}");
        }
    }
}
