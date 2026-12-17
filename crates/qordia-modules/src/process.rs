//! What runs an extension: the program that the runtime starts.

use std::collections::BTreeMap;

use qordia_manifest::{Base, Issue, Issues, key_path, package_file};
use qordia_types::module_manifest_v1 as record;
use url::Url;

/// Node.js's names of the platforms that a binary may be for: `process.platform` and
/// `process.arch`, joined by `-`.
pub const PLATFORMS: [&str; 6] = [
    "darwin-arm64",
    "darwin-x64",
    "linux-arm64",
    "linux-x64",
    "win32-arm64",
    "win32-x64",
];

/// The name in [`PLATFORMS`] of the platform with Rust's names `os` and `arch`
/// (`std::env::consts`), if it is one.
#[must_use]
pub fn platform(os: &str, arch: &str) -> Option<&'static str> {
    let os = match os {
        "windows" => "win32",
        "macos" => "darwin",
        "linux" => "linux",
        _ => return None,
    };
    let arch = match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return None,
    };
    PLATFORMS
        .into_iter()
        .find(|name| name.split_once('-') == Some((os, arch)))
}

/// The program that runs an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Process {
    /// A binary for each platform, by its name in [`PLATFORMS`].
    Bin(BTreeMap<String, Program>),
    /// A script in the module's folder, which Node.js runs.
    Node(Url),
}

/// Where a binary is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Program {
    /// A file in the module's folder.
    Own(Url),
    /// The file `path` in the npm package `package`, installed beside the module, such as the
    /// package of one platform's binary.
    Packaged {
        /// The package's name.
        package: String,
        /// The file's path in the package, with `/` between its parts.
        path: String,
    },
}

/// The program that `record` names, with its paths resolved against `base`.
pub(crate) fn check(
    record: &record::ModuleProcess,
    base: &Base,
    issues: &mut Issues,
) -> Option<Process> {
    match (record.bin.is_empty(), &record.node) {
        (false, None) => bin(&record.bin, base, issues).map(Process::Bin),
        (true, Some(node)) => issues
            .keep(base.file(node, "process.node"))
            .map(Process::Node),
        _ => {
            issues.push(Issue::new(
                "process",
                "it gives both `bin` and `node`, or neither",
                "give `bin`, the program for each platform, or `node`, a script that Node.js runs",
            ));
            None
        }
    }
}

fn bin(
    records: &BTreeMap<String, String>,
    base: &Base,
    issues: &mut Issues,
) -> Option<BTreeMap<String, Program>> {
    let fix = format!("use the names {}", PLATFORMS.join(", "));
    if records.len() > PLATFORMS.len() {
        let problem = format!("it names {} platforms", records.len());
        issues.push(Issue::new("process.bin", problem, fix));
        return None;
    }
    let mut programs = BTreeMap::new();
    for (name, raw) in records {
        let at = key_path("process.bin", name);
        if !PLATFORMS.contains(&name.as_str()) {
            let problem = format!("`{name}` is not a platform that Qordia runs on");
            issues.push(Issue::new(at, problem, &fix));
        } else if let Some(program) = issues.keep(program(raw, &at, base)) {
            programs.insert(name.clone(), program);
        }
    }
    (programs.len() == records.len()).then_some(programs)
}

/// The binary at `raw`: a file in the module's folder, or a file in an npm package.
fn program(raw: &str, at: &str, base: &Base) -> Result<Program, Issue> {
    if raw.starts_with("./") {
        return base.file(raw, at).map(Program::Own);
    }
    let Some((package, path)) = package_file(raw) else {
        let problem =
            format!("`{raw}` is not a path that starts with `./`, nor a file in a package");
        let fix = "use a path that starts with `./`, such as `./bin/pricer.exe`, or a package and a file in it, such as `@acme/pricer-win32-x64/bin/pricer.exe`";
        return Err(Issue::new(at, problem, fix));
    };
    let (package, path) = (package.to_owned(), path.to_owned());
    Ok(Program::Packaged { package, path })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platforms_are_named_as_node_names_them() {
        assert_eq!(platform("windows", "x86_64"), Some("win32-x64"));
        assert_eq!(platform("macos", "aarch64"), Some("darwin-arm64"));
        assert_eq!(platform("linux", "x86_64"), Some("linux-x64"));
        assert_eq!(platform("freebsd", "x86_64"), None);
        assert_eq!(platform("windows", "x86"), None);
    }
}
