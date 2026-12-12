//! The desk's theme, as it starts: its package found in a folder of this computer, read and
//! checked, then stacked over the default theme with the manifest's tokens.

use qordia_audit::{Event, Failure};
use qordia_auth::SecretStore;
use qordia_core::Classify;
use qordia_manifest::{Manifest, ModuleSource};
use qordia_policy::Policies;
use qordia_strings::{Catalogs, catalogs_in};
use qordia_theme::{
    MANIFEST_FILE, ThemeError, ThemeFiles, ThemePackage, ThemeStack, TokenTree, check,
    default_theme, load,
};
use semver::Version;
use serde_json::Value;

use crate::load::{Fetch, LoadError, ModuleFolders, Oversight, Package};
use crate::package_files::{Refusal, data_files, engine_issue};

/// The desk's theme, for a runtime at `version`: the package `manifest`'s `theme.source` names,
/// from a folder policy lets it come from, pinned and unpacked as a module is, and the manifest's
/// `theme.overrides` over it, stacked over the default theme; with the package's strings. `None`
/// when the manifest names no theme or tokens. The auditor records the package loaded, or the theme refused. A contrast below
/// WCAG AA in the package is only logged.
///
/// # Errors
///
/// Why what the manifest names is refused, so the desk shows the default theme.
pub async fn load_theme(
    manifest: &Manifest,
    version: &Version,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    oversight: Oversight<'_>,
    secrets: &dyn SecretStore,
) -> Result<Option<(ThemeStack, Catalogs)>, String> {
    let theme = manifest.theme();
    let from = theme.source.as_ref();
    if from.is_none() && theme.overrides.is_empty() {
        return Ok(None);
    }
    let policies = oversight.policies;
    let package = match from {
        Some(from) => {
            let package = package(manifest, from, version, fetch, folders, policies, secrets);
            package.await.map(Some)
        }
        None => Ok(None),
    };
    let stack = package.and_then(|loaded| {
        let (package, rest) = loaded.map(|(p, f, s)| (p, (f, s))).unzip();
        let (files, strings) = rest.unzip();
        let stack = stacked(manifest, package)?.with_files(files);
        Ok((stack, strings.unwrap_or_default()))
    });
    let (id, error) = match stack {
        Ok((stack, strings)) => {
            if let Some(from) = from {
                let package = stack.package();
                let version = &package.about().version().to_string();
                let id = package.about().id();
                oversight
                    .audit
                    .record(&Event::ThemeLoaded { id, version, from });
            }
            return Ok(Some((stack, strings)));
        }
        Err(refusal) => refusal,
    };
    let reason = error.to_string();
    let why = Failure {
        code: error.code(),
        reason: &reason,
    };
    let id = id.as_deref();
    oversight
        .audit
        .record(&Event::ThemeRejected { id, from, why });
    Err(reason)
}

/// The package listed at `from`, once it loads, checks clean and is made for `version`, with its
/// files and its strings.
async fn package(
    manifest: &Manifest,
    from: &ModuleSource,
    version: &Version,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
) -> Result<(ThemePackage, ThemeFiles, Catalogs), Refusal> {
    let kind = Package::Theme;
    let found = data_files(manifest, from, fetch, folders, policies, secrets, kind).await;
    let (location, source) = found.map_err(|error| (None, Box::new(error)))?;
    let invalid = |source: ThemeError| {
        let location = location.clone();
        Box::new(LoadError::Theme { location, source })
    };
    let package = load(&source).map_err(|error| (None, invalid(error)))?;
    let id = Some(package.about().id().to_owned());
    let warnings = check(&package).warnings_only();
    let warnings = warnings.map_err(|error| (id.clone(), invalid(error)))?;
    for warning in &warnings {
        tracing::warn!(%warning, "the desk's theme falls short of WCAG AA");
    }
    if let Some(issue) = engine_issue(package.about(), version, MANIFEST_FILE) {
        return Err((id, invalid(issue.into())));
    }
    let strings = package.strings().map(|folder| catalogs_in(&source, folder));
    let strings = strings
        .transpose()
        .map_err(|error| (id, invalid(error.into())))?;
    Ok((
        package,
        ThemeFiles::new(source),
        strings.unwrap_or_default(),
    ))
}

/// `package` and the manifest's tokens over it, stacked over the default theme, once they
/// resolve in every mode.
fn stacked(manifest: &Manifest, package: Option<ThemePackage>) -> Result<ThemeStack, Refusal> {
    let id = package
        .as_ref()
        .map(|package| package.about().id().to_owned());
    let invalid = |source: ThemeError| {
        let location = "the desk's theme".to_owned();
        (id.clone(), Box::new(LoadError::Theme { location, source }))
    };
    let overrides = &manifest.theme().overrides;
    let desk = if overrides.is_empty() {
        None
    } else {
        let document = Value::Object(overrides.clone());
        Some(TokenTree::parse(&document, "theme.overrides").map_err(invalid)?)
    };
    let default = default_theme().map_err(invalid)?;
    ThemeStack::new(default, package, desk).map_err(invalid)
}
