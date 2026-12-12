//! The test desk's modules and what machine policy locks of their settings, read from JSON.

use qordia_core::{AppId, Limit};
use qordia_manifest::Manifest;
use qordia_modules::fakes::listed;
use qordia_modules::{Lock, Locks, Registry};
use serde_json::Value;
use url::Url;

/// What machine policy locks of `locked`, a JSON array of `LockedSettings` entries. Unlike
/// policy, which locks every setting when it cannot read an entry, a test desk fails.
pub(crate) fn locks(locked: &str) -> Result<Locks, String> {
    let bad = |problem: String| format!("`locked`: {problem}");
    let locked: Vec<String> = serde_json::from_str(locked).map_err(|e| bad(e.to_string()))?;
    Limit::PolicyEntries
        .check(locked.len())
        .map_err(|e| bad(e.to_string()))?;
    let each = locked.iter().map(|raw| Lock::parse(raw).map_err(bad));
    Ok(Locks::new(each.collect::<Result<_, _>>()?))
}

/// The registry of `modules`, a JSON array of module manifests, for the desk of `manifest` at
/// `location`. Each is listed as if from npm, with no ceiling, and checked against this runtime's
/// version. As in the runtime, a module keeps running when one of its contributions is dropped.
pub(crate) fn registry(
    manifest: &Manifest,
    modules: &str,
    location: &Url,
) -> Result<Registry, String> {
    let modules: Vec<Value> = serde_json::from_str(modules).map_err(|e| e.to_string())?;
    Limit::Modules
        .check(modules.len())
        .map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    for (n, module) in modules.iter().enumerate() {
        let at = location.join(&format!("modules/{n}/qordia-module.json"));
        let at = at.map_err(|e| e.to_string())?;
        let parsed = qordia_modules::parse(module.to_string().as_bytes(), &at);
        list.push(listed(parsed.map_err(|e| e.to_string())?));
    }
    let apps: Vec<AppId> = manifest.apps().iter().map(|app| app.id.clone()).collect();
    let version = semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    let (registry, problems) = Registry::build(list, &apps, &version);
    let left_out: Vec<String> = problems
        .iter()
        .filter(|problem| problem.left_out.is_some())
        .map(ToString::to_string)
        .collect();
    if left_out.is_empty() {
        Ok(registry)
    } else {
        Err(left_out.join("\n"))
    }
}
