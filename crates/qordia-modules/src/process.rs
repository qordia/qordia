//! What runs an extension: the program that the runtime starts.

use std::collections::BTreeMap;

use qordia_manifest::{Base, Issue, Issues, key_path, package_file};
use qordia_types::module_manifest_v1 as record;
pub use qordia_types::module_manifest_v1::ProgramPlatform as Platform;
use url::Url;

/// The platform with Rust's names `os` and `arch` (`std::env::consts`), if a binary may be for it.
#[must_use]
pub fn platform(os: &str, arch: &str) -> Option<Platform> {
    match (os, arch) {
        ("macos", "aarch64") => Some(Platform::DarwinArm64),
        ("macos", "x86_64") => Some(Platform::DarwinX64),
        ("linux", "aarch64") => Some(Platform::LinuxArm64),
        ("linux", "x86_64") => Some(Platform::LinuxX64),
        ("windows", "aarch64") => Some(Platform::Win32Arm64),
        ("windows", "x86_64") => Some(Platform::Win32X64),
        _ => None,
    }
}

/// The program that runs an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Process {
    /// A binary for each platform.
    Bin(BTreeMap<Platform, Program>),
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
    records: &BTreeMap<Platform, String>,
    base: &Base,
    issues: &mut Issues,
) -> Option<BTreeMap<Platform, Program>> {
    let mut programs = BTreeMap::new();
    for (&name, raw) in records {
        let at = key_path("process.bin", &name.to_string());
        if let Some(program) = issues.keep(program(raw, &at, base)) {
            programs.insert(name, program);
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
        let named = |os, arch| platform(os, arch).map(|it| it.to_string());
        assert_eq!(named("windows", "x86_64").as_deref(), Some("win32-x64"));
        assert_eq!(named("macos", "aarch64").as_deref(), Some("darwin-arm64"));
        assert_eq!(named("linux", "x86_64").as_deref(), Some("linux-x64"));
        assert_eq!(platform("freebsd", "x86_64"), None);
        assert_eq!(platform("windows", "x86"), None);
    }
}
