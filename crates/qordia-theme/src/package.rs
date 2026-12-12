//! A theme package: `qordia-theme.json`, its resolver document and the token files it names,
//! read through a [`ThemeSource`] within [`Limit::ThemeFiles`] files of [`Limit::ThemeBytes`].

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, decode, is_lowercase_name, not_blank};
use qordia_types::theme_v1::{Backdrop, ThemeAccent, ThemeManifest};
use semver::{Version, VersionReq};
use serde_json::Value as Json;

use crate::assets::{self, Assets};
use crate::error::ThemeError;
use crate::files;
use crate::resolver::{self, Modes};
use crate::source::{Listed, SourceError, ThemeFile, ThemeSource};
use crate::tree::TokenTree;

/// The file at the root of every theme.
pub const MANIFEST_FILE: &str = "qordia-theme.json";
const SCHEMA: &str = "schemas/theme.v1.json";

/// A theme, read and checked: what it says of itself, its assets, and its tokens in each mode.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemePackage {
    id: String,
    version: Version,
    engine: VersionReq,
    name: String,
    product_name: Option<String>,
    system_accent: bool,
    backdrop: Backdrop,
    assets: Assets,
    pub(crate) modes: Modes,
}

impl ThemePackage {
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

    /// What the runtime calls itself under this theme: its product name, else `Qordia`.
    #[must_use]
    pub fn product(&self) -> &str {
        self.product_name.as_deref().unwrap_or("Qordia")
    }

    /// Whether `color.accent` is the system's accent colour.
    #[must_use]
    pub const fn system_accent(&self) -> bool {
        self.system_accent
    }

    /// What module windows show behind their pages.
    #[must_use]
    pub const fn backdrop(&self) -> Backdrop {
        self.backdrop
    }

    /// Its images, fonts and sounds.
    #[must_use]
    pub const fn assets(&self) -> &Assets {
        &self.assets
    }
}

/// Reads and checks the theme `source` holds.
///
/// # Errors
///
/// [`ThemeError`] with every problem found: a file that is not data, a `package.json` that runs
/// something, a manifest or token file that is not valid, or more than the limits allow.
pub fn load(source: &dyn ThemeSource) -> Result<ThemePackage, ThemeError> {
    let listed = source.list(Limit::ModuleFiles.max()).map_err(|error| {
        let fix = format!("keep the theme to {} files", Limit::ModuleFiles.max());
        Issue::new(".", format!("its files cannot be listed: {error}"), fix)
    })?;
    let mut issues = Issues::default();
    files::check_files(&listed, &mut issues);
    let manifest =
        ThemeFile::parse(MANIFEST_FILE).map_err(|p| Issue::new(".", p, "report this"))?;
    let mut reader = Reader::new(source);
    let package_json = listed.iter().find(|l| l.path == "package.json");
    if let Some(file) = package_json.and_then(|l| ThemeFile::parse(&l.path).ok()) {
        let bytes = reader.bytes(&file, &mut issues);
        files::check_package_json(&bytes.unwrap_or_default(), &mut issues);
    }
    let record = reader
        .bytes(&manifest, &mut issues)
        .and_then(|bytes| issues.keep(decode::<ThemeManifest>(&bytes, SCHEMA)));
    let package = record.and_then(|record| package(&record, &listed, &mut reader, &mut issues));
    issues.finish(package).map_err(ThemeError::from)
}

fn package(
    record: &ThemeManifest,
    listed: &[Listed],
    reader: &mut Reader<'_>,
    issues: &mut Issues,
) -> Option<ThemePackage> {
    let id_fine = is_lowercase_name(&record.id, b".-")
        && Limit::ModuleIdLength.check(record.id.len()).is_ok();
    if !id_fine {
        let fix = format!(
            "use lowercase letters and digits with `.` and `-` inside, at most {} characters, such as `acme.brand`",
            Limit::ModuleIdLength.max()
        );
        issues.push(Issue::new(
            "id",
            format!("`{}` is not a theme id", record.id),
            fix,
        ));
    }
    let version = issues.keep(Version::parse(&record.version).map_err(|error| {
        Issue::new(
            "version",
            format!("`{}` is not a version: {error}", record.version),
            "use a version such as `1.2.0`",
        )
    }));
    let engine = issues.keep(VersionReq::parse(&record.engine).map_err(|error| {
        Issue::new(
            "engine",
            format!("`{}` is not a range of versions: {error}", record.engine),
            "use a range such as `^0.5.0`",
        )
    }));
    let named = not_blank(&record.name, "name".to_owned(), "name the theme", issues);
    let product = record.product_name.as_ref();
    let product_fine = product.is_none_or(|p| {
        not_blank(
            p,
            "productName".to_owned(),
            "name the product, or leave it out",
            issues,
        )
    });
    let assets = assets::assets(record.assets.as_ref(), listed, issues);
    let modes = tokens(&record.tokens, reader, issues);
    let fine = id_fine && named && product_fine;
    let (version, engine, modes) = (version?, engine?, modes?);
    fine.then(|| ThemePackage {
        id: record.id.clone(),
        version,
        engine,
        name: record.name.clone(),
        product_name: record.product_name.clone(),
        system_accent: record.accent == Some(ThemeAccent::System),
        backdrop: record
            .chrome
            .as_ref()
            .and_then(|c| c.backdrop)
            .unwrap_or_default(),
        assets,
        modes,
    })
}

/// The tokens of each mode, from the resolver document at `path`.
fn tokens(path: &str, reader: &mut Reader<'_>, issues: &mut Issues) -> Option<Modes> {
    let file = ThemeFile::parse(path.strip_prefix("./").unwrap_or(path));
    let file = issues.keep(file.map_err(|problem| {
        Issue::new("tokens", problem, "give the path of the resolver document")
    }))?;
    let document = reader.json(&file, issues)?;
    resolver::modes(&document, &file, reader, issues)
}

/// Reads a theme's files once each, within the limits.
pub(crate) struct Reader<'a> {
    source: &'a dyn ThemeSource,
    read: BTreeMap<ThemeFile, Json>,
    files: usize,
    bytes: usize,
}

impl<'a> Reader<'a> {
    const fn new(source: &'a dyn ThemeSource) -> Self {
        Self {
            source,
            read: BTreeMap::new(),
            files: 0,
            bytes: 0,
        }
    }

    /// The bytes of `file`, counted against the limits.
    fn bytes(&mut self, file: &ThemeFile, issues: &mut Issues) -> Option<Vec<u8>> {
        self.files += 1;
        let fix = "use fewer token files";
        if !qordia_manifest::within(file.as_str(), self.files, Limit::ThemeFiles, fix, issues) {
            return None;
        }
        let room = Limit::ThemeBytes.max().saturating_sub(self.bytes);
        let bytes = self.source.read(file, room).map_err(|error| {
            let fix = match error {
                SourceError::TooLarge => format!(
                    "keep the theme's JSON under {} bytes in all",
                    Limit::ThemeBytes.max()
                ),
                SourceError::Missing | SourceError::Unreadable(_) => {
                    "add the file, or fix the path to it".to_owned()
                }
            };
            Issue::new(file.as_str(), format!("it cannot be read: {error}"), fix)
        });
        let bytes = issues.keep(bytes)?;
        self.bytes += bytes.len();
        Some(bytes)
    }

    /// The JSON of `file`, read once.
    fn json(&mut self, file: &ThemeFile, issues: &mut Issues) -> Option<Json> {
        if let Some(json) = self.read.get(file) {
            return Some(json.clone());
        }
        let bytes = self.bytes(file, issues)?;
        let json = files::json(&bytes)
            .map_err(|problem| Issue::new(file.as_str(), problem, "fix the file"));
        let json = issues.keep(json)?;
        self.read.insert(file.clone(), json.clone());
        Some(json)
    }

    /// The tokens of a source of a set or context of the resolver document `resolver`: a token
    /// document written in place, or a `$ref` to a token file, relative to `resolver`, whose
    /// top-level entries the `$ref`'s others replace.
    pub(crate) fn source(
        &mut self,
        source: &Json,
        resolver: &ThemeFile,
        issues: &mut Issues,
    ) -> Option<TokenTree> {
        let at = resolver.as_str();
        let Some(reference) = source.get("$ref") else {
            return keep_tree(TokenTree::parse(source, at), issues);
        };
        let file = reference
            .as_str()
            .filter(|r| !r.contains('#'))
            .ok_or_else(|| "a source refers to a token file or to `#/sets/<name>`".to_owned())
            .and_then(|r| resolver.sibling(r));
        let file =
            issues.keep(file.map_err(|problem| Issue::new(at, problem, "fix the `$ref`")))?;
        let mut document = self.json(&file, issues)?;
        if let (Some(document), Some(others)) = (document.as_object_mut(), source.as_object()) {
            let others = others.iter().filter(|(key, _)| *key != "$ref");
            document.extend(others.map(|(key, value)| (key.clone(), value.clone())));
        }
        keep_tree(TokenTree::parse(&document, file.as_str()), issues)
    }
}

fn keep_tree(tree: Result<TokenTree, ThemeError>, issues: &mut Issues) -> Option<TokenTree> {
    match tree {
        Ok(tree) => Some(tree),
        Err(error) => {
            for issue in error.issues() {
                issues.push(issue.clone());
            }
            None
        }
    }
}
