//! What a theme package, or a string package, may hold: data, never code.

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, utf8_text};
use serde_json::Value as Json;

use crate::source::{Listed, ThemeFile, ThemeSource};

/// The files of the package `source` holds, each problem with them in `issues` (one that is not
/// data, or a `package.json` that runs something or brings other packages), and the bytes of its
/// manifest, the file `manifest`. `read` reads a file, or puts why it cannot in `issues`.
///
/// # Errors
///
/// Why its files cannot be listed.
pub fn open_package(
    source: &dyn ThemeSource,
    manifest: &str,
    issues: &mut Issues,
    mut read: impl FnMut(&ThemeFile, &mut Issues) -> Option<Vec<u8>>,
) -> Result<(Vec<Listed>, Option<Vec<u8>>), Issue> {
    let listed = list_package(source)?;
    check_files(&listed, issues);
    let file = |path: &str| ThemeFile::parse(path).map_err(|p| Issue::new(".", p, "report this"));
    if listed.iter().any(|listed| listed.path == "package.json") {
        let bytes = read(&file("package.json")?, issues);
        check_package_json(&bytes.unwrap_or_default(), issues);
    }
    let bytes = read(&file(manifest)?, issues);
    Ok((listed, bytes))
}

/// The files of the package `source` holds, within [`Limit::ModuleFiles`].
///
/// # Errors
///
/// Why they cannot be listed.
pub fn list_package(source: &dyn ThemeSource) -> Result<Vec<Listed>, Issue> {
    source.list(Limit::ModuleFiles.max()).map_err(|error| {
        let fix = format!("keep the package to {} files", Limit::ModuleFiles.max());
        Issue::new(".", format!("its files cannot be listed: {error}"), fix)
    })
}

/// The extensions of the data a package may hold: JSON, images, fonts, sounds and text.
const DATA: [&str; 16] = [
    "json", "png", "svg", "webp", "ico", "jpg", "jpeg", "woff2", "woff", "ttf", "otf", "wav",
    "ogg", "mp3", "md", "txt",
];

/// The names, in any case, of the files without an extension that npm puts in packages.
const NOTES: [&str; 5] = ["license", "licence", "readme", "changelog", "notice"];

/// The scripts npm runs when it installs a package, from the registry or from git.
const INSTALL_SCRIPTS: [&str; 8] = [
    "preinstall",
    "install",
    "postinstall",
    "preprepare",
    "prepare",
    "postprepare",
    "prepack",
    "postpack",
];

/// The fields of a `package.json`, or of what npm's registry lists of it, that have npm install
/// other packages with it, whose own scripts any later install of the desk without
/// `--ignore-scripts` runs. `_hasShrinkwrap` is the registry's: the package holds an
/// `npm-shrinkwrap.json`, whose packages npm installs.
const DEPENDENCIES: [&str; 6] = [
    "dependencies",
    "optionalDependencies",
    "peerDependencies",
    "bundleDependencies",
    "bundledDependencies",
    "_hasShrinkwrap",
];

/// The JSON of a file, or why it has none, for people.
pub(crate) fn json(bytes: &[u8]) -> Result<Json, String> {
    let text = utf8_text(bytes).map_err(|error| format!("it is not UTF-8 text: {error}"))?;
    serde_json::from_str(text).map_err(|error| format!("it is not JSON: {error}"))
}

/// Whether a package may hold `file`: data of a type it allows, never code.
#[must_use]
pub fn is_data(file: &ThemeFile) -> bool {
    let extension = file.extension();
    if extension.is_empty() {
        let name = file.name().to_ascii_lowercase();
        return NOTES.iter().any(|note| name.starts_with(note));
    }
    DATA.contains(&extension.as_str())
}

/// Whether npm installs other packages for a package holding the file at `path`: the packages an
/// `npm-shrinkwrap.json` lists, or those in a `node_modules` folder.
fn brings_packages(path: &str) -> bool {
    path.eq_ignore_ascii_case("npm-shrinkwrap.json")
        || path
            .split('/')
            .any(|part| part.eq_ignore_ascii_case("node_modules"))
}

/// Reports each file of `listed` a package may not hold: code, a path no package may hold, and
/// files that bring other packages.
pub fn check_files(listed: &[Listed], issues: &mut Issues) {
    for Listed { path, .. } in listed {
        if brings_packages(path) {
            let problem = "a theme or string package brings no other package";
            issues.push(Issue::new(
                path.as_str(),
                problem,
                format!("remove `{path}`"),
            ));
            continue;
        }
        match ThemeFile::parse(path) {
            Err(problem) => issues.push(Issue::new(
                path.as_str(),
                problem,
                "rename the file, or leave it out of the package",
            )),
            Ok(file) if !is_data(&file) => {
                let problem =
                    "a theme or string package holds only JSON, images, fonts, sounds and text";
                issues.push(Issue::new(
                    path.as_str(),
                    problem,
                    format!("remove `{file}`"),
                ));
            }
            Ok(_) => {}
        }
    }
}

/// Reports a `package.json` that gives commands (`bin` or `directories.bin`), a script npm runs
/// when it installs the package, or other packages npm installs with it.
pub fn check_package_json(bytes: &[u8], issues: &mut Issues) {
    let Ok(package) = json(bytes) else {
        issues.push(Issue::new(
            "package.json",
            "it is not JSON",
            "fix package.json",
        ));
        return;
    };
    let mut refuse = |field: &str, problem: &str| {
        let fix = format!("remove `{field}`");
        issues.push(Issue::new(format!("package.json#{field}"), problem, fix));
    };
    let directories = package.get("directories").and_then(|d| d.get("bin"));
    for (field, given) in [
        ("bin", package.get("bin")),
        ("directories.bin", directories),
    ] {
        if given.is_some() {
            refuse(field, "a theme or string package gives no commands");
        }
    }
    let scripts = package.get("scripts").and_then(Json::as_object);
    for script in INSTALL_SCRIPTS
        .iter()
        .filter(|s| scripts.is_some_and(|all| all.contains_key(**s)))
    {
        let problem = "a theme or string package runs nothing when it is installed";
        refuse(&format!("scripts.{script}"), problem);
    }
    for field in DEPENDENCIES
        .iter()
        .filter(|f| package.get(**f).is_some_and(names_any))
    {
        refuse(field, "a theme or string package brings no other package");
    }
}

/// Whether a field of dependencies names any: not empty, and not `false`.
fn names_any(given: &Json) -> bool {
    match given {
        Json::Object(names) => !names.is_empty(),
        Json::Array(names) => !names.is_empty(),
        Json::Bool(all) => *all,
        Json::Null => false,
        Json::Number(_) | Json::String(_) => true,
    }
}
