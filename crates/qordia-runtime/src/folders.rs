//! Where a module loads from: the folders it may come from, and the checks on where it lands.

use std::path::{Path, PathBuf};

use qordia_core::Limit;
use qordia_manifest::ModuleSource;
use qordia_modules::MANIFEST_FILE;
use qordia_policy::{Policies, PolicyError};
use url::Url;

use crate::load::{Fetch, Fetched, LoadError, Package, load_bytes};
use crate::policy::origin;

/// The `qordia-module.json` of the module listed as `source`, and the folder it loaded from after
/// any redirect: from the first of `folders` that `policies` let it come from, once they allow
/// where it loaded from.
pub(crate) async fn from_folders(
    (first, other): (Url, Option<Url>),
    source: &ModuleSource,
    fetch: &impl Fetch,
    own: Option<&Path>,
    policies: &Policies,
) -> Result<(Fetched, Url), LoadError> {
    let admits = |folder: &Url| policies.check_module_origin(origin(source, folder, own));
    let folder = match (admits(&first), other) {
        (Ok(()), _) => first,
        (Err(_), Some(other)) if admits(&other).is_ok() => other,
        (Err(source), _) => return Err(refused(Package::Module, &first, source)),
    };
    let loaded = load_bytes(&manifest_in(&folder), Limit::ManifestBytes.max(), fetch).await?;
    let landed = folder_of(&loaded.url);
    admits(&landed).map_err(|source| refused(Package::Module, &landed, source))?;
    Ok((loaded, landed))
}

/// The `qordia-module.json` in `folder`.
pub(crate) fn manifest_in(folder: &Url) -> Url {
    let mut location = folder.clone();
    location.set_path(&format!("{}{MANIFEST_FILE}", location.path()));
    location
}

/// The folder of the file at `url`.
pub(crate) fn folder_of(url: &Url) -> Url {
    let mut folder = url.clone();
    let path = url.path();
    let end = path.rfind('/').map_or(0, |slash| slash + 1);
    folder.set_path(path.get(..end).unwrap_or_default());
    folder.set_query(None);
    folder.set_fragment(None);
    folder
}

/// Why the `package` at `folder` may not run.
pub(crate) fn refused(package: Package, folder: &Url, source: PolicyError) -> LoadError {
    LoadError::PackageRefused {
        package,
        location: folder.to_string(),
        source,
    }
}

/// The folder of the npm package `name` in the nearest `node_modules` at or above `folder`, as
/// Node.js finds it, but never at the root of a drive, where on Windows any user may make folders,
/// nor outside the folder `top` when given.
pub(crate) fn nearest_package(folder: &Path, name: &str, top: Option<&Path>) -> Option<PathBuf> {
    for each in folder.ancestors() {
        // The root of a drive.
        each.parent()?;
        if top.is_some_and(|top| !each.starts_with(top)) {
            return None;
        }
        let package = each.join("node_modules").join(name);
        if package.is_dir() {
            return Some(package);
        }
    }
    None
}

/// The folder of the extension that is the npm package `name`: in the `node_modules` folder beside
/// the local manifest `manifest`, and nowhere else, as its program runs as the user.
pub(crate) fn extension_folder(manifest: &Url, name: &str) -> Result<Url, LoadError> {
    let missing = || LoadError::NoExtension {
        name: name.to_owned(),
    };
    let path = manifest.to_file_path().map_err(|()| missing())?;
    let folder = path.parent().ok_or_else(missing)?;
    let found = nearest_package(folder, name, Some(folder)).ok_or_else(missing)?;
    Url::from_directory_path(found).map_err(|()| missing())
}

/// The folder of the npm package `name`: the runtime's own in `own`, else the one in the nearest
/// `node_modules` above the folder of `manifest` when that is a local file. Another user of the
/// computer may have put that one there, so only in development (`dev`) does it go first, with the
/// runtime's own for when it may not run. Package managers may link it from elsewhere: the bundle
/// server follows the link.
pub(crate) fn package_folders(
    manifest: &Url,
    name: &str,
    own: Option<&Path>,
    dev: bool,
) -> Result<(Url, Option<Url>), LoadError> {
    let missing = || LoadError::NoPackage {
        name: name.to_owned(),
    };
    let path = manifest.to_file_path().unwrap_or_default();
    let installed = path
        .parent()
        .and_then(|folder| nearest_package(folder, name, None));
    let own = own.map(|own| own.join(name)).filter(|p| p.is_dir());
    let url = |folder: PathBuf| Url::from_directory_path(folder).map_err(|()| missing());
    match (installed, own) {
        (Some(installed), Some(own)) if dev => Ok((url(installed)?, Some(url(own)?))),
        (_, Some(only)) | (Some(only), None) => Ok((url(only)?, None)),
        (None, None) => Err(missing()),
    }
}
