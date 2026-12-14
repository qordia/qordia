//! The files of a package of data, a theme or a string package, in a folder of this computer,
//! and finding that folder.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use qordia_auth::SecretStore;
use qordia_manifest::{Issue, Manifest, ModuleSource};
use qordia_modules::engine_problem;
use qordia_policy::Policies;
use qordia_theme::{About, Listed, SourceError, ThemeFile, ThemeSource};
use semver::Version;
use url::Url;

use crate::files::{ReadError, inside, read_file};
use crate::folders::{package_folders, refused};
use crate::load::{Fetch, LoadError, ModuleFolders, Package};
use crate::pinned::unpack_pinned;
use crate::policy::origin;

/// A package of data in a folder of this computer, a theme or a string package. Adapter of
/// [`ThemeSource`].
pub(crate) struct FolderFiles {
    /// The folder, once links are followed.
    root: PathBuf,
}

impl FolderFiles {
    /// The package in `folder`, once it is found.
    fn new(folder: &Path) -> std::io::Result<Self> {
        Ok(Self {
            root: folder.canonicalize()?,
        })
    }
}

impl ThemeSource for FolderFiles {
    /// Every file below the folder, with a bounded walk: every file and folder counts towards
    /// `max`. A link is listed as a file, whatever it leads to, so a package that links a folder
    /// is refused.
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

/// A walk of a package's folder: what it has listed, the folders it has still to list, and how many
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

/// Why the package `about` tells of is not made for a runtime at `version`, at the `engine` of
/// its manifest, the file `manifest`, if it is not.
pub(crate) fn engine_issue(about: &About, version: &Version, manifest: &str) -> Option<Issue> {
    let problem = engine_problem(about.engine(), version)?;
    let fix = "use a version of the package made for this runtime";
    Some(Issue::new(format!("{manifest}#engine"), problem, fix))
}

/// Why a theme or string package was refused, with its id once its manifest was read.
pub(crate) type Refusal = (Option<String>, Box<LoadError>);

/// The files of the `package` listed at `from`, in the folder [`data_folder`] finds, and where
/// that folder is, for people.
pub(crate) async fn data_files(
    manifest: &Manifest,
    from: &ModuleSource,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
    package: Package,
) -> Result<(String, FolderFiles), LoadError> {
    let folder = data_folder(manifest, from, fetch, folders, policies, secrets, package).await?;
    let files = FolderFiles::new(&folder).map_err(|source| LoadError::Read {
        path: folder.clone(),
        source,
    })?;
    Ok((folder.display().to_string(), files))
}

/// The folder of this computer the package listed at `from` is in, once policy lets it come
/// from there: an npm package installed beside the manifest, a folder, or a pinned `.tgz`
/// unpacked as a module's is.
async fn data_folder(
    manifest: &Manifest,
    from: &ModuleSource,
    fetch: &impl Fetch,
    folders: ModuleFolders<'_>,
    policies: &Policies,
    secrets: &dyn SecretStore,
    package: Package,
) -> Result<PathBuf, LoadError> {
    let url = match from {
        ModuleSource::Pinned { tarball, integrity } => {
            // Which unpacking admitted where it comes from.
            let pinned = (tarball, integrity, package);
            let unpacked = unpack_pinned(pinned, folders.pinned, fetch, policies, secrets).await?;
            return local(&unpacked, package);
        }
        ModuleSource::Package(name) => {
            // The runtime has no theme and no strings of its own in a package.
            let folders = ModuleFolders {
                own: None,
                ..folders
            };
            package_folders(manifest.location(), name, folders)?.0
        }
        ModuleSource::Folder(url) | ModuleSource::Remote(url) => url.clone(),
    };
    policies
        .check_module_origin(origin(from, &url, None))
        .map_err(|source| refused(package, &url, source))?;
    local(&url, package)
}

/// The folder at the `file:` URL `url`, where a `package` is.
fn local(url: &Url, package: Package) -> Result<PathBuf, LoadError> {
    url.to_file_path().map_err(|()| LoadError::NotLocal {
        package,
        location: url.to_string(),
    })
}
