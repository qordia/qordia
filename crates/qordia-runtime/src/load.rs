//! Loading the manifest and the modules it lists: a local file is read here; a URL goes through
//! the `Fetch` port.

use std::collections::BTreeSet;
use std::future::Future;
use std::path::{Path, PathBuf};

use qordia_audit::{Auditor, Event, Failure};
use qordia_auth::{SecretStore, SecretString};
use qordia_core::{AppId, Classify, ErrorCode, Limit};
use qordia_manifest::{INSPECTOR, Manifest, ManifestError, ModuleEntry, ModuleSource, Permission};
use qordia_modules::{Listed, Module, Registry};
use qordia_policy::Policies;
use semver::Version;
use url::Url;

use crate::files::{ReadError, invalid, read_file};
use crate::folders::{extension_folder, from_folders, manifest_in, package_folders, refused};
use crate::pinned::unpack_pinned;
use crate::programs::program_of;

mod error;
mod manifest;

pub use error::{FetchError, LoadError, Package};
pub(crate) use manifest::read_checked;
pub use manifest::{desk_pin, load_manifest, manifest_bytes};

/// A fetched response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// The final URL, after redirects. Relative references resolve against it.
    pub url: Url,
    /// The body, at most the `max_bytes` asked for.
    pub body: Vec<u8>,
}

/// The `Fetch` port: an HTTP GET. `qordia-adapter-http` implements it.
pub trait Fetch: Send + Sync {
    /// GETs `url`, sending `authorization`, if any, as its `Authorization`, but never to another
    /// origin after a redirect, and never into a log. The implementation has a timeout, which may
    /// grow with `max_bytes`, follows at most `qordia_core::Limit::Redirects` redirects, each to a
    /// URL that `qordia_manifest::check_network` accepts, and stops reading once the body passes
    /// `max_bytes`.
    fn fetch(
        &self,
        url: &Url,
        max_bytes: usize,
        authorization: Option<&SecretString>,
    ) -> impl Future<Output = Result<Fetched, FetchError>> + Send;
}

/// Where the desk finds modules on this computer.
#[derive(Clone, Copy, Debug)]
pub struct ModuleFolders<'a> {
    /// The runtime's own modules, each in the folder of its name, such as `<own>/@qordia/dock`.
    pub own: Option<&'a Path>,
    /// The desk's own folder for pinned modules, which [`crate::forget_unpinned`] tidies.
    pub pinned: Option<&'a Path>,
    /// Whether the desk is in development: a package installed beside it comes before the runtime's
    /// own, and it gets the inspector.
    pub dev: bool,
}

/// What a desk answers to as it loads: machine policy, which may refuse what it lists, and the
/// auditor, which records what loads and what does not.
#[derive(Clone, Copy)]
pub struct Oversight<'a> {
    /// Machine policy.
    pub policies: &'a Policies,
    /// The run's auditor.
    pub audit: &'a Auditor,
}

fn parsed<T>(
    loaded: &Fetched,
    parse: fn(&[u8], &Url) -> Result<T, ManifestError>,
) -> Result<T, LoadError> {
    parse(&loaded.body, &loaded.url).map_err(|source| LoadError::Invalid {
        location: loaded.url.to_string(),
        source,
    })
}

/// Loads the modules and then the extensions `manifest` lists, for a runtime at `version`, and
/// with `dev`, for a desk started with `--dev`, Qordia's inspector after them: each one's
/// `qordia-module.json`, from its package, folder, URL or pinned `.tgz`, then the desk's registry
/// of them. One of the runtime's own packages, in `folders`, comes before one installed beside
/// the manifest, but in development after it: the first that policy lets it come from. A pinned
/// module is kept and unpacked in the desk's own folder for them, if it has one, and its `.tgz` is
/// fetched with the token `secrets` keep for its registry, if any. A module that cannot be loaded, that policy does not allow, or that the
/// registry refuses, is left out, and the reasons are returned. The auditor records each module
/// loaded or left out. A contribution the registry refuses is only logged.
pub async fn load_modules(
    manifest: &Manifest,
    version: &Version,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    oversight: Oversight<'_>,
    secrets: &dyn SecretStore,
) -> (Registry, Vec<String>) {
    let (policies, audit) = (oversight.policies, oversight.audit);
    let inspector = if folders.dev {
        inspector(manifest, folders.own)
    } else {
        None
    };
    let listed = manifest.modules().iter().chain(manifest.extensions());
    let entries: Vec<&ModuleEntry> = listed.chain(&inspector).collect();
    // All at once, then all their icons at once, so a slow server holds the desk up for two
    // fetch timeouts at most, more only while a large pinned module loads for the first time.
    let loads = entries
        .iter()
        .map(|entry| load_module(manifest, entry, fetch, folders, policies, secrets));
    let loaded = futures_util::future::join_all(loads).await;
    let mut listed: Vec<Listed> = Vec::new();
    let mut left_out = Vec::new();
    for (entry, result) in entries.into_iter().zip(loaded) {
        let added = inspector.as_ref() == Some(entry);
        match result {
            // The desk lists one already, from a folder of its own say.
            Ok(module) if added && listed.iter().any(|l| l.module.id.clashes(&module.id)) => {}
            Ok(module) => listed.push(Listed {
                entry: entry.clone(),
                module,
            }),
            Err(error) => {
                let (code, reason) = (error.code(), error.to_string());
                left_out.push(rejected_module(audit, None, &entry.source, code, reason));
            }
        }
    }
    let listed = runnable(listed, manifest.location(), audit, &mut left_out);
    let apps: Vec<AppId> = manifest.apps().iter().map(|app| app.id.clone()).collect();
    let (mut registry, problems) = Registry::build(listed, &apps, version);
    registry.set_icons(crate::icons::read_icons(&registry, manifest.location(), fetch).await);
    registry.set_locks(policies.locked_settings());
    for problem in problems {
        let Some(from) = &problem.left_out else {
            tracing::warn!(%problem, "the desk does without a module's contribution");
            continue;
        };
        let (id, reason) = (Some(problem.module.as_str()), problem.to_string());
        let code = ErrorCode::InvalidInput;
        left_out.push(rejected_module(audit, id, from, code, reason));
    }
    for loaded in registry.modules() {
        audit.record(&Event::ModuleLoaded {
            id: loaded.module.id.as_str(),
            version: &loaded.module.version.to_string(),
            from: &loaded.entry.source,
        });
    }
    (registry, left_out)
}

/// Of `listed` by the desk whose manifest is at `desk`, all but the extensions with no program on
/// this computer, whose reasons are added to `left_out` and recorded by `audit`. Those in the wrong
/// list are left out after, with why.
fn runnable(
    listed: Vec<Listed>,
    desk: &Url,
    audit: &Auditor,
    left_out: &mut Vec<String>,
) -> Vec<Listed> {
    let mut runnable = Vec::with_capacity(listed.len());
    for each in listed {
        if each.entry.extension
            && each.module.process().is_some()
            && let Err(reason) = program_of(&each.module, desk)
        {
            let (id, from) = (Some(each.module.id.as_str()), &each.entry.source);
            let code = ErrorCode::NotFound;
            left_out.push(rejected_module(audit, id, from, code, reason));
            continue;
        }
        runnable.push(each);
    }
    runnable
}

/// Has `audit` record that the module `id`, if its manifest was read, listed at `from`, was left
/// out, with the error's `code` and `reason`. Returns the reason.
fn rejected_module(
    audit: &Auditor,
    id: Option<&str>,
    from: &ModuleSource,
    code: ErrorCode,
    reason: String,
) -> String {
    let why = Failure {
        code,
        reason: &reason,
    };
    audit.record(&Event::ModuleRejected { id, from, why });
    reason
}

/// The inspector a desk started with `--dev` gets after the modules `manifest` lists: the
/// runtime's own, in `own`, with only `desk.inspect`. `None` when the desk lists the package, or
/// as many modules as it may.
fn inspector(manifest: &Manifest, own: Option<&Path>) -> Option<ModuleEntry> {
    let (modules, extensions) = (manifest.modules(), manifest.extensions());
    let package = ModuleSource::Package(INSPECTOR.to_owned());
    if modules
        .iter()
        .chain(extensions)
        .any(|entry| entry.source == package)
    {
        return None;
    }
    if modules.len().saturating_add(extensions.len()) >= Limit::Modules.max() {
        tracing::warn!("the desk lists as many modules as it may, so it has no inspector");
        return None;
    }
    let folder = own.map(|own| own.join(INSPECTOR))?;
    let folder = Url::from_directory_path(folder).ok()?;
    Some(ModuleEntry {
        source: ModuleSource::Folder(folder),
        permissions: Some(BTreeSet::from([Permission::DeskInspect])),
        ..ModuleEntry::package(INSPECTOR)
    })
}

/// Loads the module `entry` names, and checks its id with `policies`: a pinned one from the folder
/// its `.tgz` is unpacked in, named by its `.tgz`, fetched with the token `secrets` keep for its
/// registry; any other from the first of its folders that `policies` let it come from.
async fn load_module(
    manifest: &Manifest,
    entry: &ModuleEntry,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
) -> Result<Module, LoadError> {
    let own = folders.own;
    let (loaded, named) = match &entry.source {
        ModuleSource::Pinned { tarball, integrity } => {
            let cache = folders.pinned;
            let pinned = (tarball, integrity, Package::Module);
            let folder = unpack_pinned(pinned, cache, fetch, policies, secrets).await?;
            let location = manifest_in(&folder);
            let loaded = load_bytes(&location, Limit::ManifestBytes.max(), fetch).await?;
            (loaded, tarball.clone())
        }
        ModuleSource::Folder(folder) | ModuleSource::Remote(folder) => {
            let folders = (folder.clone(), None);
            from_folders(folders, &entry.source, fetch, own, policies).await?
        }
        ModuleSource::Package(name) if entry.extension => {
            let found = (extension_folder(manifest.location(), name)?, None);
            from_folders(found, &entry.source, fetch, own, policies).await?
        }
        ModuleSource::Package(name) => {
            let found = package_folders(manifest.location(), name, own, folders.dev)?;
            from_folders(found, &entry.source, fetch, own, policies).await?
        }
    };
    let module = parsed(&loaded, qordia_modules::parse)?;
    policies
        .check_module(&module.id)
        .map_err(|source| refused(Package::Module, &named, source))?;
    Ok(module)
}

/// Reads a `file:` URL, or fetches a network URL through `fetch`, refusing anything over
/// `max_bytes`. A file is read at most one byte past the cap.
///
/// # Errors
///
/// [`LoadError`] when the bytes cannot be read or fetched, or are too large.
pub async fn load_bytes(
    url: &Url,
    max_bytes: usize,
    fetch: &impl Fetch,
) -> Result<Fetched, LoadError> {
    load_with(url, max_bytes, fetch, None).await
}

/// As [`load_bytes`], sending `authorization` with a network fetch.
pub(crate) async fn load_with(
    url: &Url,
    max_bytes: usize,
    fetch: &impl Fetch,
    authorization: Option<&SecretString>,
) -> Result<Fetched, LoadError> {
    if url.scheme() != "file" {
        return fetch
            .fetch(url, max_bytes, authorization)
            .await
            .map_err(|source| LoadError::Fetch {
                url: url.clone(),
                source,
            });
    }
    let path = url.to_file_path().map_err(|()| LoadError::Read {
        path: PathBuf::from(url.path()),
        source: invalid("the URL names no local file"),
    })?;
    let body = read_file(&path, max_bytes).map_err(|error| match error {
        ReadError::Io(source) => LoadError::Read { path, source },
        ReadError::TooLarge { max } => LoadError::TooLarge {
            location: url.clone(),
            max,
        },
    })?;
    Ok(Fetched {
        url: url.clone(),
        body,
    })
}
