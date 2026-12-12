//! What a package of data says of itself in its manifest: a theme's, or a string package's.

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, is_module_id, not_blank};
use semver::{Version, VersionReq};

use crate::source::ThemeFile;

/// The fields every package of data has in its manifest, and how to name its kind.
#[derive(Clone, Copy, Debug)]
pub struct Header<'a> {
    /// What the package is, for people, such as `theme`.
    pub kind: &'a str,
    /// An id of its kind, for the fix, such as `acme.brand`.
    pub example: &'a str,
    /// Its id, such as `acme.brand`.
    pub id: &'a str,
    /// Its version, such as `1.2.0`.
    pub version: &'a str,
    /// The runtime versions it works with, as a range such as `^0.5.0`.
    pub engine: &'a str,
    /// Its name for people.
    pub name: &'a str,
}

/// What a package of data says of itself, once it checks clean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    id: String,
    version: Version,
    engine: VersionReq,
    name: String,
}

impl About {
    /// Its id, such as `acme.brand`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its version.
    #[must_use]
    pub const fn version(&self) -> &Version {
        &self.version
    }

    /// The runtime versions it works with.
    #[must_use]
    pub const fn engine(&self) -> &VersionReq {
        &self.engine
    }

    /// Its name for people.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// What the package `header` is of says of itself, once its id, version, range and name check
/// clean, each problem in `issues`.
pub fn check_header(header: Header<'_>, issues: &mut Issues) -> Option<About> {
    let Header {
        kind,
        example,
        id,
        version,
        engine,
        name,
    } = header;
    let id_fine = is_module_id(id);
    if !id_fine {
        let fix = format!(
            "use lowercase letters and digits with `.` and `-` inside, at most {} characters, such as `{example}`",
            Limit::ModuleIdLength.max()
        );
        issues.push(Issue::new("id", format!("`{id}` is not a {kind} id"), fix));
    }
    let version = issues.keep(Version::parse(version).map_err(|error| {
        Issue::new(
            "version",
            format!("`{version}` is not a version: {error}"),
            "use a version such as `1.2.0`",
        )
    }));
    let engine = issues.keep(VersionReq::parse(engine).map_err(|error| {
        Issue::new(
            "engine",
            format!("`{engine}` is not a range of versions: {error}"),
            "use a range such as `^0.5.0`",
        )
    }));
    let named = not_blank(name, "name".to_owned(), &format!("name the {kind}"), issues);
    let (version, engine) = (version?, engine?);
    (id_fine && named).then(|| About {
        id: id.to_owned(),
        version,
        engine,
        name: name.to_owned(),
    })
}

/// The folder of strings `path` names, such as `strings`, or `None` with the problem in `issues`.
pub fn strings_folder(path: &str, issues: &mut Issues) -> Option<ThemeFile> {
    let path = path.strip_prefix("./").unwrap_or(path);
    let file = ThemeFile::parse(path.strip_suffix('/').unwrap_or(path));
    issues.keep(file.map_err(|problem| {
        Issue::new(
            "strings",
            problem,
            "give the path of a folder, such as `strings`",
        )
    }))
}
