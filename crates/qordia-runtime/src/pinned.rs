//! What a desk pins by its integrity: modules, themes and string packages, each a `.tgz`, and the
//! team's files. A copy of each is kept, and checked against its hash on every start, and each `.tgz`
//! is unpacked afresh, so that nothing changed since, on the server or on this computer, runs.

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
use crate::load::{Fetch, Fetched, LoadError, Package, load_with};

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
    let failed = |reason: &str| LoadError::Unpack {
        package,
        location: tarball.clone(),
        reason: reason.to_owned(),
    };
    let cache = cache.ok_or_else(|| failed("there is no folder for local data to unpack it in"))?;
    let [copy, folder] = names(&integrity.key()).map(|name| cache.join(name));
    let pinned = (tarball, integrity, package);
    let copy = (Some(copy.as_path()), Limit::ModuleBytes.max());
    let authorization = || registry_authorization(tarball, secrets);
    let loaded = load_pinned(pinned, copy, fetch, authorization, admits).await?;
    unpack(&loaded.body, &folder).map_err(|reason| failed(&reason))?;
    Url::from_directory_path(&folder).map_err(|()| failed("its folder has no URL"))
}

/// The names in the cache of what belongs to the package whose integrity has `key`: the copy of its
/// `.tgz`, and the folder this process unpacks it in.
fn names(key: &str) -> [String; 2] {
    [
        format!("{key}.tgz"),
        format!("{key}-{}", std::process::id()),
    ]
}

/// The name in the cache of the copy of the team file pinned by `integrity`.
pub(crate) fn team_name(integrity: &Integrity) -> String {
    format!("{}.json", integrity.key())
}

/// What removes from `cache` what no module, theme, string package or team file of `manifest` pins
/// any more, and what other processes unpacked, some of it each time. Only the desk that runs should
/// run it, once it is sure to, and away from the thread that shows its windows.
pub fn forget_unpinned(manifest: &Manifest, cache: &Path) -> impl FnOnce() + Send + 'static {
    let listed = manifest.modules().iter().map(|entry| &entry.source);
    let packages = listed
        .chain(manifest.theme().source.as_ref())
        .chain(manifest.strings())
        .filter_map(|source| match source {
            ModuleSource::Pinned { integrity, .. } => Some(integrity),
            _ => None,
        });
    let team = manifest.team().into_iter();
    let team = team.flat_map(|team| [&team.file].into_iter().chain(team.roles.values()));
    let team = team.filter_map(|file| file.integrity.as_ref());
    let kept: Vec<String> = packages
        .flat_map(|integrity| names(&integrity.key()))
        .chain(team.map(team_name))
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

/// What `integrity` pins at `location`, at most `max` bytes, and where it came from, once `admits`
/// allows that and where the manifest names it. The bytes at `copy`, if there is a place for one, are
/// used while they match. Otherwise they are fetched, with what `authorization` gives, and kept there.
pub(crate) async fn load_pinned(
    (location, integrity, package): (&Url, &Integrity, Package),
    (copy, max): (Option<&Path>, usize),
    fetch: &impl Fetch,
    authorization: impl FnOnce() -> Option<SecretString>,
    admits: impl Fn(&Url) -> Result<(), LoadError>,
) -> Result<Fetched, LoadError> {
    admits(location)?;
    let kept = copy.and_then(|copy| read_file(copy, max).ok());
    if let Some(body) = kept.filter(|bytes| integrity.matches(bytes)) {
        let url = location.clone();
        return Ok(Fetched { url, body });
    }
    let loaded = load_with(location, max, fetch, authorization().as_ref()).await?;
    admits(&loaded.url)?;
    if !integrity.matches(&loaded.body) {
        return Err(LoadError::Tampered {
            package,
            location: location.clone(),
        });
    }
    if let Some(copy) = copy {
        keep(copy, &loaded.body);
    }
    Ok(loaded)
}

/// Keeps `bytes` at `copy` for the next start.
fn keep(copy: &Path, bytes: &[u8]) {
    let folder = copy.parent().map_or(Ok(()), fs::create_dir_all);
    if let Err(error) = folder.and_then(|()| fs::write(copy, bytes)) {
        tracing::warn!(%error, copy = %copy.display(), "cannot keep a copy of what the desk pins");
    }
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
