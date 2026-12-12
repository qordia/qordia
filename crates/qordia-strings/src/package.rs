//! A string package: `qordia-strings.json` and the catalogs in its folder, read through a
//! [`ThemeSource`], as it holds only data, as a theme does.

use core::fmt;

use qordia_core::{Classify, ErrorCode, Limit};
use qordia_manifest::{Issue, Issues, ManifestError, decode, within};
use qordia_theme::{
    About, Header, Listed, SourceError, ThemeFile, ThemeSource, check_header, list_package,
    open_package, strings_folder,
};
use qordia_types::strings_v1::StringsManifest;

use crate::catalog::{Entries, catalog};
use crate::locale::Locale;

/// Strings by locale, each locale's in a file of its own.
pub type Catalogs = Vec<(Locale, Entries)>;

/// The file at the root of every string package.
pub const MANIFEST_FILE: &str = "qordia-strings.json";
const SCHEMA: &str = "schemas/strings.v1.json";

/// A string package, read and checked: what it says of itself, and its strings by locale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringsPackage {
    about: About,
    catalogs: Catalogs,
}

impl StringsPackage {
    /// What it says of itself.
    #[must_use]
    pub const fn about(&self) -> &About {
        &self.about
    }

    /// Its strings, by locale, in the order its files were listed.
    #[must_use]
    pub fn into_catalogs(self) -> Catalogs {
        self.catalogs
    }
}

/// Why a string package was refused: between 1 and [`Limit::ManifestIssues`] problems, each with
/// where it is and a fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringsError(ManifestError);

impl StringsError {
    /// The problems, in the order they were found.
    #[must_use]
    pub fn issues(&self) -> &[Issue] {
        self.0.issues()
    }
}

impl From<Issue> for StringsError {
    fn from(issue: Issue) -> Self {
        Self(issue.into())
    }
}

impl fmt::Display for StringsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write_as(f, "the string package")
    }
}

impl std::error::Error for StringsError {}

impl Classify for StringsError {
    fn code(&self) -> ErrorCode {
        ErrorCode::InvalidInput
    }
}

/// Reads and checks the string package `source` holds.
///
/// # Errors
///
/// [`StringsError`] with every problem found: a file that is not data, a `package.json` that runs
/// something, a manifest or catalog that is not valid, or more than the limits allow.
pub fn load(source: &dyn ThemeSource) -> Result<StringsPackage, StringsError> {
    let (mut issues, room) = (Issues::default(), Limit::ManifestBytes.max());
    let read = |file: &ThemeFile, issues: &mut Issues| read(source, file.as_str(), room, issues);
    let (listed, bytes) = open_package(source, MANIFEST_FILE, &mut issues, read)?;
    let record = bytes.and_then(|bytes| issues.keep(decode::<StringsManifest>(&bytes, SCHEMA)));
    let package = record.and_then(|record| package(&record, source, &listed, &mut issues));
    issues.finish(package).map_err(StringsError)
}

fn package(
    record: &StringsManifest,
    source: &dyn ThemeSource,
    listed: &[Listed],
    issues: &mut Issues,
) -> Option<StringsPackage> {
    let header = Header {
        kind: "string package",
        example: "acme.strings-fr",
        id: &record.id,
        version: &record.version,
        engine: &record.engine,
        name: &record.name,
    };
    let about = check_header(header, issues);
    let folder = strings_folder(&record.strings, issues);
    let catalogs = folder.map(|folder| catalogs(source, listed, &folder, issues));
    Some(StringsPackage {
        about: about?,
        catalogs: catalogs?,
    })
}

/// The strings in the folder `folder` of the package `source` holds, such as a theme's: one
/// catalog a locale.
///
/// # Errors
///
/// Every problem found.
pub fn catalogs_in(
    source: &dyn ThemeSource,
    folder: &ThemeFile,
) -> Result<Catalogs, ManifestError> {
    let listed = list_package(source)?;
    let mut issues = Issues::default();
    let found = catalogs(source, &listed, folder, &mut issues);
    issues.finish(Some(found))
}

/// The strings in `folder`, of the files `source` holds, `listed`: one file for each locale, named
/// for it, such as `fr.json`, within [`Limit::StringLocales`] files of [`Limit::StringBytes`] in
/// all. Each problem goes in `issues`. Other files, such as a `README.md`, are left alone.
fn catalogs(
    source: &dyn ThemeSource,
    listed: &[Listed],
    folder: &ThemeFile,
    issues: &mut Issues,
) -> Catalogs {
    let prefix = format!("{}/", folder.as_str());
    let files: Vec<(&str, &str)> = listed
        .iter()
        .filter_map(|file| {
            let stem = file.path.strip_prefix(&prefix)?.strip_suffix(".json")?;
            Some((file.path.as_str(), stem))
        })
        .collect();
    let fix = format!("keep to {} locales", Limit::StringLocales.max());
    if !within(
        folder.as_str(),
        files.len(),
        Limit::StringLocales,
        &fix,
        issues,
    ) {
        return Vec::new();
    }
    let mut total = 0;
    let mut found = Vec::with_capacity(files.len());
    for (path, stem) in files {
        let fix = "name each file for its locale, such as `fr.json`";
        let locale = Locale::parse(stem).map_err(|problem| Issue::new(path, problem, fix));
        let Some(locale) = issues.keep(locale) else {
            continue;
        };
        let room = Limit::StringBytes.max().saturating_sub(total);
        let Some(bytes) = read(source, path, room, issues) else {
            continue;
        };
        total += bytes.len();
        found.push((locale, catalog(&bytes, path, issues)));
    }
    found
}

/// The bytes of the file at `path`, at most `max`, or `None` with the problem in `issues`.
fn read(source: &dyn ThemeSource, path: &str, max: usize, issues: &mut Issues) -> Option<Vec<u8>> {
    let file = ThemeFile::parse(path).map_err(|problem| Issue::new(path, problem, "rename it"));
    let file = issues.keep(file)?;
    let bytes = source.read(&file, max).map_err(|error| {
        let fix = match error {
            SourceError::TooLarge => format!(
                "keep the package's strings under {} bytes in all",
                Limit::StringBytes.max()
            ),
            SourceError::Missing | SourceError::Unreadable(_) => "add the file".to_owned(),
        };
        Issue::new(path, format!("it cannot be read: {error}"), fix)
    });
    issues.keep(bytes)
}
