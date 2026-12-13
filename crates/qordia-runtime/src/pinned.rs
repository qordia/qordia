//! Modules and themes pinned by their integrity: each one's `.tgz` is checked against its hash on
//! every start and unpacked afresh, so that nothing changed since, on the server or on this
//! computer, runs.

use std::fs;
use std::io;
use std::path::Path;

use qordia_auth::{SecretStore, SecretString, authorization, registry_entry};
use qordia_core::Limit;
use qordia_manifest::{Integrity, Manifest, ModuleSource};
use qordia_modules::tgz_files;
use qordia_policy::{ModuleOrigin, Policies};
use url::Url;

use crate::files::read_file;
use crate::folders::refused;
use crate::load::{Fetch, LoadError, Package, load_with};

/// Most files and folders [`forget_unpinned`] removes at once.
const FORGOTTEN: usize = 64;

/// The folder in `cache` where the `package` pinned to `tarball` by `integrity` is unpacked for
/// this process, so that starting a desk that runs already changes nothing it uses. `policies`
/// must allow the `.tgz` where the desk lists it, and where it loads from after any redirect. The
/// copy of it kept in `cache` is used while it matches; otherwise it is loaded again, with the
/// token `secrets` keep for its registry, if any.
pub(crate) async fn unpack_pinned(
    (tarball, integrity, package): (&Url, &Integrity, Package),
    cache: Option<&Path>,
    fetch: &impl Fetch,
    policies: &Policies,
    secrets: &dyn SecretStore,
) -> Result<Url, LoadError> {
    let admits = |url: &Url| {
        let origin = ModuleOrigin::Pinned(url);
        policies
            .check_module_origin(origin)
            .map_err(|source| refused(package, url, source))
    };
    admits(tarball)?;
    let failed = |reason: &str| LoadError::Unpack {
        package,
        location: tarball.clone(),
        reason: reason.to_owned(),
    };
    let cache = cache.ok_or_else(|| failed("there is no folder for local data to unpack it in"))?;
    let [copy, folder] = names(&integrity.key()).map(|name| cache.join(name));
    let bytes = match read_file(&copy, Limit::ModuleBytes.max()) {
        Ok(bytes) if integrity.matches(&bytes) => bytes,
        _ => load_pinned((tarball, integrity, package), &copy, fetch, secrets, admits).await?,
    };
    unpack(&bytes, &folder).map_err(|reason| failed(&reason))?;
    Url::from_directory_path(&folder).map_err(|()| failed("its folder has no URL"))
}

/// The names in the cache of what belongs to the module whose integrity has `key`: the copy of its
/// `.tgz`, and the folder this process unpacks it in.
fn names(key: &str) -> [String; 2] {
    [
        format!("{key}.tgz"),
        format!("{key}-{}", std::process::id()),
    ]
}

/// What removes from `cache` what no module, theme or string package of `manifest` pins any more,
/// and what other processes unpacked, some of it each time. Only the desk that runs should run it,
/// once it is sure to, and away from the thread that shows its windows.
pub fn forget_unpinned(manifest: &Manifest, cache: &Path) -> impl FnOnce() + Send + 'static {
    let listed = manifest.modules().iter().map(|entry| &entry.source);
    let kept: Vec<String> = listed
        .chain(manifest.theme().source.as_ref())
        .chain(manifest.strings())
        .filter_map(|source| match source {
            ModuleSource::Pinned { integrity, .. } => Some(integrity.key()),
            _ => None,
        })
        .flat_map(|key| names(&key))
        .collect();
    let cache = cache.to_owned();
    move || {
        let Ok(items) = fs::read_dir(&cache) else {
            return;
        };
        let unkept = items
            .flatten()
            .filter(|item| !kept.iter().any(|kept| item.file_name() == kept.as_str()));
        for item in unkept.take(FORGOTTEN) {
            let path = item.path();
            let removed = match item.file_type() {
                Ok(kind) if kind.is_dir() => fs::remove_dir_all(&path),
                _ => fs::remove_file(&path),
            };
            if let Err(error) = removed {
                tracing::warn!(%error, path = %path.display(), "cannot remove a package no longer pinned");
            }
        }
    }
}

/// The `Authorization` for the registry that serves `tarball` over https, from the token `secrets`
/// keep in its [`registry_entry`], as [`authorization`] sends it. When the token cannot be read,
/// the `.tgz` is fetched without it.
fn registry_authorization(tarball: &Url, secrets: &dyn SecretStore) -> Option<SecretString> {
    if tarball.scheme() != "https" {
        return None;
    }
    let entry = registry_entry(&tarball.origin().ascii_serialization());
    let kept = secrets.load(&entry).unwrap_or_else(|error| {
        tracing::warn!(%error, entry, "cannot read a registry's token, so the package is fetched without it");
        None
    })?;
    authorization(&kept, "Bearer")
}

/// The `.tgz` of the `package` at `tarball`, fetched with the token `secrets` keep for its
/// registry, if any, once `admits` allows where it loaded from and it matches `integrity`, keeping
/// a copy at `copy`.
async fn load_pinned(
    (tarball, integrity, package): (&Url, &Integrity, Package),
    copy: &Path,
    fetch: &impl Fetch,
    secrets: &dyn SecretStore,
    admits: impl Fn(&Url) -> Result<(), LoadError>,
) -> Result<Vec<u8>, LoadError> {
    let authorization = registry_authorization(tarball, secrets);
    let most = Limit::ModuleBytes.max();
    let loaded = load_with(tarball, most, fetch, authorization.as_ref()).await?;
    admits(&loaded.url)?;
    if !integrity.matches(&loaded.body) {
        return Err(LoadError::Tampered {
            package,
            location: tarball.clone(),
        });
    }
    let kept = copy
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(copy, &loaded.body));
    if let Err(error) = kept {
        tracing::warn!(%error, copy = %copy.display(), "cannot keep a copy of a package's .tgz");
    }
    Ok(loaded.body)
}

/// Unpacks the `.tgz` `bytes`, as [`tgz_files`] reads it, into `folder`, emptied first.
fn unpack(bytes: &[u8], folder: &Path) -> Result<(), String> {
    let files = tgz_files(bytes)?;
    let cannot = |error: io::Error| format!("cannot unpack it into {}: {error}", folder.display());
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(cannot(error)),
        _ => fs::create_dir_all(folder).map_err(cannot)?,
    }
    for (path, contents) in files {
        let target = folder.join(path);
        let parent = target.parent().map_or(Ok(()), fs::create_dir_all);
        parent
            .and_then(|()| fs::write(&target, contents))
            .map_err(cannot)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use qordia_modules::fakes::tgz;

    use super::*;

    #[test]
    fn a_pinned_package_is_unpacked_afresh() {
        let folder = tempfile::tempdir().unwrap();
        let into = folder.path().join("m");
        fs::create_dir_all(into.join("old")).unwrap();
        fs::write(into.join("old/left.js"), "x").unwrap();
        unpack(&tgz(&[(b"package/a/b.json", b"{}")]), &into).unwrap();
        assert_eq!(fs::read(into.join("a/b.json")).unwrap(), b"{}");
        assert!(!into.join("old").exists());
        let refused = unpack(&tgz(&[(b"package/../evil.js", b"x")]), &into).unwrap_err();
        assert!(
            refused.ends_with("whose every part is a plain name"),
            "{refused}"
        );
        assert!(
            into.join("a/b.json").exists(),
            "a refused .tgz changes nothing"
        );
    }
}
