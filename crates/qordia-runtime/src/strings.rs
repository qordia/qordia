//! The desk's strings, as it starts: its theme's, then each of its string packages', found in a
//! folder of this computer, read and checked.

use qordia_audit::{Event, Failure};
use qordia_auth::SecretStore;
use qordia_core::Classify;
use qordia_manifest::{Manifest, ModuleSource};
use qordia_policy::Policies;
use qordia_strings::{Catalogs, MANIFEST_FILE, Strings, StringsError, StringsPackage, load};
use semver::Version;

use crate::load::{Fetch, LoadError, ModuleFolders, Oversight, Package};
use crate::package_files::{Refusal, data_files, engine_issue};

/// Each string package `manifest` lists, in its order, for a runtime at `version`: from a folder
/// policy lets it come from, pinned and unpacked as a module is, and checked; or why it is left
/// out. The auditor records each loaded or refused.
pub async fn load_strings(
    manifest: &Manifest,
    version: &Version,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    oversight: Oversight<'_>,
    secrets: &dyn SecretStore,
) -> Vec<Result<StringsPackage, String>> {
    let policies = oversight.policies;
    // All at once, as modules are, so a slow server holds the desk up for one fetch timeout.
    let loads = manifest
        .strings()
        .iter()
        .map(|from| package(manifest, from, version, fetch, folders, policies, secrets));
    let loaded = futures_util::future::join_all(loads).await;
    let listed = manifest.strings().iter().zip(loaded);
    listed
        .map(|(from, loaded)| audited(loaded, from, oversight))
        .collect()
}

/// `loaded`, the package listed at `from`, as the auditor records it, or why it was refused.
fn audited(
    loaded: Result<StringsPackage, Refusal>,
    from: &ModuleSource,
    oversight: Oversight<'_>,
) -> Result<StringsPackage, String> {
    match loaded {
        Ok(package) => {
            let (id, version) = (package.about().id(), &package.about().version().to_string());
            let loaded = Event::StringsLoaded { id, version, from };
            oversight.audit.record(&loaded);
            Ok(package)
        }
        Err((id, error)) => {
            let reason = error.to_string();
            let why = Failure {
                code: error.code(),
                reason: &reason,
            };
            let id = id.as_deref();
            oversight
                .audit
                .record(&Event::StringsRejected { id, from, why });
            Err(reason)
        }
    }
}

/// The package listed at `from`, once it loads, checks clean and is made for `version`.
async fn package(
    manifest: &Manifest,
    from: &ModuleSource,
    version: &Version,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
) -> Result<StringsPackage, Refusal> {
    let kind = Package::Strings;
    let found = data_files(manifest, from, fetch, folders, policies, secrets, kind).await;
    let (location, source) = found.map_err(|error| (None, Box::new(error)))?;
    let invalid = |id: Option<String>, source: StringsError| {
        let location = location.clone();
        (id, Box::new(LoadError::Strings { location, source }))
    };
    let package = load(&source).map_err(|error| invalid(None, error))?;
    if let Some(issue) = engine_issue(package.about(), version, MANIFEST_FILE) {
        return Err(invalid(Some(package.about().id().to_owned()), issue.into()));
    }
    Ok(package)
}

/// The desk's strings: `theme`'s, then those of each of `packages` that loaded, in order, each
/// over those before. Why a package is left out is logged and goes in `left_out`.
pub(crate) fn desk_strings(
    theme: Catalogs,
    packages: Vec<Result<StringsPackage, String>>,
    left_out: &mut Vec<String>,
) -> Strings {
    let mut catalogs = theme;
    for loaded in packages {
        match loaded {
            Ok(package) => catalogs.extend(package.into_catalogs()),
            Err(reason) => {
                tracing::warn!(%reason, "a string package is left out");
                left_out.push(reason);
            }
        }
    }
    let mut strings = Strings::default();
    for (locale, entries) in catalogs {
        strings.add(locale, entries);
    }
    strings
}
