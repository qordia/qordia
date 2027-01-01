//! Which native apps of a desk can start on this computer, for `qordia doctor`, which has the runtime
//! say so.

use qordia_manifest::{AppSource, Manifest};
use qordia_policy::NativeRules;
use serde::Serialize;

use crate::native::Natives;

/// A native app of a desk, and whether its program can start on this computer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckedNative {
    app_id: String,
    title: String,
    /// Where its program is, as far as it was found.
    path: String,
    /// Why it cannot start, if so.
    #[serde(skip_serializing_if = "Option::is_none")]
    unavailable: Option<String>,
}

/// Checks each native app of `manifest`'s desk as [`Launcher`](crate::Launcher) does before it starts
/// one, as far as `rules` let them start.
#[must_use]
pub fn check_natives(manifest: &Manifest, rules: NativeRules) -> Vec<CheckedNative> {
    let natives = Natives::new(rules, manifest.location());
    let checked = manifest.apps().iter().filter_map(|app| {
        let AppSource::Native(native) = &app.source else {
            return None;
        };
        let (path, unavailable) = match natives.find(native) {
            Ok(path) => (path, None),
            Err(why) => (why.path, Some(why.reason)),
        };
        Some(CheckedNative {
            app_id: app.id.to_string(),
            title: app.title.clone(),
            path,
            unavailable,
        })
    });
    checked.collect()
}
