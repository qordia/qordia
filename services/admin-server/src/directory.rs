//! A desk's apps as an FDC3 app directory has them.

use std::collections::BTreeSet;

use qordia_manifest::{App, AppSource, Manifest};
use qordia_permissions::Principal;
use serde_json::{Result, Value};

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

/// The apps of `desk` that a user with `roles` has, in its order.
pub(crate) fn applications(desk: &Manifest, roles: &BTreeSet<String>) -> Result<Vec<Value>> {
    let apps = desk.apps().iter();
    let theirs = apps.filter(|app| Principal::App(app).is_for(roles));
    theirs.map(entry).collect()
}

/// The directory's entry of `app`, with whole URLs, as the directory is not where the manifest is.
fn entry(app: &App) -> Result<Value> {
    let mut record = app.record.clone();
    if let AppSource::Remote(url) = &app.source {
        record.details.url = url.to_string();
    }
    record.icons.clone_from(&app.listing.icons);
    record.screenshots.clone_from(&app.listing.screenshots);
    let mut entry = serde_json::to_value(record)?;
    if let Value::Object(fields) = &mut entry {
        fields.retain(|name, _| FIELDS.contains(&name.as_str()));
    }
    Ok(entry)
}
