//! The desk's theme, as it starts: its package found in a folder of this computer, read through
//! [`FolderTheme`] and checked, then stacked over the default theme with the manifest's tokens.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use qordia_audit::{Event, Failure};
use qordia_auth::SecretStore;
use qordia_core::Classify;
use qordia_manifest::{Issue, Manifest, ModuleSource};
use qordia_modules::engine_problem;
use qordia_policy::Policies;
use qordia_theme::{
    Listed, SourceError, ThemeError, ThemeFile, ThemeFiles, ThemePackage, ThemeSource, ThemeStack,
    TokenTree, check, default_theme, load,
};
use semver::Version;
use serde_json::Value;
use url::Url;

use crate::files::{ReadError, inside, read_file};
use crate::folders::{package_folders, refused};
use crate::load::{Fetch, LoadError, ModuleFolders, Oversight, Package};
use crate::pinned::unpack_pinned;
use crate::policy::origin;

/// A theme package in a folder of this computer. Adapter of [`ThemeSource`].
struct FolderTheme {
    /// The folder, once links are followed.
    root: PathBuf,
}

impl FolderTheme {
    /// The theme in `folder`, once it is found.
    fn new(folder: &Path) -> std::io::Result<Self> {
        Ok(Self {
            root: folder.canonicalize()?,
        })
    }
}

impl ThemeSource for FolderTheme {
    /// Every file below the folder, with a bounded walk: every file and folder counts towards
    /// `max`. A link is listed as a file, whatever it leads to, so a theme that links a folder is
    /// refused.
    fn list(&self, max: usize) -> Result<Vec<Listed>, SourceError> {
        let mut walk = Walk {
            listed: Vec::new(),
            folders: vec![(self.root.clone(), String::new())],
            left: max,
        };
        for _ in 0..=max {
            let Some((folder, prefix)) = walk.folders.pop() else {
                return Ok(walk.listed);
            };
            for entry in fs::read_dir(&folder).map_err(|error| unreadable(&error))? {
                walk.add(&entry.map_err(|error| unreadable(&error))?, &prefix)?;
            }
        }
        Err(SourceError::TooLarge)
    }

    fn read(&self, file: &ThemeFile, max: usize) -> Result<Vec<u8>, SourceError> {
        let real = inside(&self.root, &self.root.join(file.as_str()));
        let real = real.map_err(|error| missing(&error))?;
        read_file(&real, max).map_err(|error| match error {
            ReadError::TooLarge { .. } => SourceError::TooLarge,
            ReadError::Io(error) => missing(&error),
        })
    }
}

/// A walk of a theme's folder: what it has listed, the folders it has still to list, and how many
/// more files and folders it may meet.
struct Walk {
    listed: Vec<Listed>,
    folders: Vec<(PathBuf, String)>,
    left: usize,
}

impl Walk {
    /// Lists `entry`, of the folder at `prefix`, or keeps it to list if it is a folder.
    fn add(&mut self, entry: &fs::DirEntry, prefix: &str) -> Result<(), SourceError> {
        self.left = self.left.checked_sub(1).ok_or(SourceError::TooLarge)?;
        let Ok(name) = entry.file_name().into_string() else {
            return Err(SourceError::Unreadable(
                "a file's name is not Unicode".into(),
            ));
        };
        let path = format!("{prefix}{name}");
        // Of the entry itself, not of what a link leads to.
        let metadata = entry.metadata().map_err(|error| unreadable(&error))?;
        if metadata.is_dir() {
            self.folders.push((entry.path(), format!("{path}/")));
        } else {
            let bytes = metadata.len();
            self.listed.push(Listed { path, bytes });
        }
        Ok(())
    }
}

fn unreadable(error: &std::io::Error) -> SourceError {
    SourceError::Unreadable(error.to_string())
}

fn missing(error: &std::io::Error) -> SourceError {
    if error.kind() == ErrorKind::NotFound {
        SourceError::Missing
    } else {
        unreadable(error)
    }
}

/// The desk's theme, for a runtime at `version`: the package `manifest`'s `theme.source` names,
/// from a folder policy lets it come from, pinned and unpacked as a module is, and the manifest's
/// `theme.overrides` over it, stacked over the default theme. `None` when the manifest names no
/// theme or tokens. The auditor records the package loaded, or the theme refused. A contrast below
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
) -> Result<Option<ThemeStack>, String> {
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
        let (package, files) = loaded.unzip();
        stacked(manifest, package).map(|stack| stack.with_files(files))
    });
    let (id, error) = match stack {
        Ok(stack) => {
            if let Some(from) = from {
                let package = stack.package();
                let version = &package.version().to_string();
                let id = package.id();
                oversight
                    .audit
                    .record(&Event::ThemeLoaded { id, version, from });
            }
            return Ok(Some(stack));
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

/// Why the theme was refused, with the package's id once its manifest was read.
type Refusal = (Option<String>, Box<LoadError>);

/// The package listed at `from`, once it loads, checks clean and is made for `version`, with its
/// files.
async fn package(
    manifest: &Manifest,
    from: &ModuleSource,
    version: &Version,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
) -> Result<(ThemePackage, ThemeFiles), Refusal> {
    let folder = folder(manifest, from, fetch, folders, policies, secrets).await;
    let folder = folder.map_err(|error| (None, Box::new(error)))?;
    let invalid = |source: ThemeError| {
        let location = folder.display().to_string();
        Box::new(LoadError::Theme { location, source })
    };
    let source = FolderTheme::new(&folder).map_err(|source| {
        let path = folder.clone();
        (None, Box::new(LoadError::Read { path, source }))
    })?;
    let package = load(&source).map_err(|error| (None, invalid(error)))?;
    let id = Some(package.id().to_owned());
    let warnings = check(&package).warnings_only();
    let warnings = warnings.map_err(|error| (id.clone(), invalid(error)))?;
    for warning in &warnings {
        tracing::warn!(%warning, "the desk's theme falls short of WCAG AA");
    }
    if let Some(problem) = engine_problem(package.engine(), version) {
        let fix = "use a version of the theme made for this runtime";
        let issue = Issue::new("qordia-theme.json#engine", problem, fix);
        return Err((id, invalid(issue.into())));
    }
    Ok((package, ThemeFiles::new(source)))
}

/// The folder of this computer the package listed at `from` is in, once policy lets it come
/// from there: an npm package installed beside the manifest, a folder, or a pinned `.tgz`
/// unpacked as a module's is.
async fn folder(
    manifest: &Manifest,
    from: &ModuleSource,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
) -> Result<PathBuf, LoadError> {
    let url = match from {
        ModuleSource::Pinned { tarball, integrity } => {
            // Which unpacking admitted where it comes from.
            let pinned = (tarball, integrity, Package::Theme);
            return local(&unpack_pinned(pinned, folders.pinned, fetch, policies, secrets).await?);
        }
        ModuleSource::Package(name) => package_folders(manifest.location(), name, None)?.0,
        ModuleSource::Folder(url) | ModuleSource::Remote(url) => url.clone(),
    };
    policies
        .check_module_origin(origin(from, &url, None))
        .map_err(|source| refused(Package::Theme, &url, source))?;
    local(&url)
}

/// The folder at the `file:` URL `url`.
fn local(url: &Url) -> Result<PathBuf, LoadError> {
    url.to_file_path().map_err(|()| LoadError::Theme {
        location: url.to_string(),
        source: Issue::new(
            "theme.source",
            "a theme is in a folder of this computer",
            "install the theme beside the manifest, or pin its .tgz with `integrity`",
        )
        .into(),
    })
}

/// `package` and the manifest's tokens over it, stacked over the default theme, once they
/// resolve in every mode.
fn stacked(manifest: &Manifest, package: Option<ThemePackage>) -> Result<ThemeStack, Refusal> {
    let id = package.as_ref().map(|package| package.id().to_owned());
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
