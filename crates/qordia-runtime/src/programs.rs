//! What runs an extension on this computer: its program for this platform, in its own folder or in
//! a package that npm installed with it, found as Node.js finds packages.

use std::path::{Path, PathBuf};

use qordia_modules::{Module, Platform, Process, Program as Listed, platform};
use url::Url;

use crate::folders::nearest_package;
use crate::processes::Program;

/// The program of the extension `module` on this computer, for the desk whose manifest is at
/// `desk`.
///
/// # Errors
///
/// Why it has none, for people: it is not an extension, it has no program for this platform, or
/// the program is not there.
pub(crate) fn program_of(module: &Module, desk: &Url) -> Result<Program, String> {
    match module.process().ok_or("it is not an extension")? {
        Process::Node(script) => Ok(Program::Node(file(script)?)),
        Process::Bin(programs) => {
            let here = platform(std::env::consts::OS, std::env::consts::ARCH)
                .ok_or("Qordia runs extensions on Windows, macOS and Linux, on x64 and arm64")?;
            let listed = programs.get(&here);
            let listed = listed.ok_or_else(|| format!("it has no program for {here}"))?;
            binary(module, desk, here, listed).map(Program::Binary)
        }
    }
}

/// The binary `listed` for the platform `here`: in the folder of `module`, or in a package that
/// Node.js would find from there, but only in the folder of the desk's manifest `desk`, as another
/// user of the computer may write to the folders above it.
fn binary(module: &Module, desk: &Url, here: Platform, listed: &Listed) -> Result<PathBuf, String> {
    let (package, path) = match listed {
        Listed::Own(url) => return file(url),
        Listed::Packaged { package, path } => (package, path),
    };
    // A package manager may link the extension's folder from its own store, beside the packages
    // it depends on.
    let folder = real(&path_of(&module.folder)?)?;
    let desk = path_of(desk)?;
    let top = real(desk.parent().unwrap_or(&desk))?;
    let installed = nearest_package(&folder, package, Some(&top)).ok_or_else(|| {
        format!(
            "the package `{package}`, which holds its program for {here}, is not installed: npm \
             installs it with the extension, unless it leaves out optional dependencies"
        )
    })?;
    let program = path.split('/').fold(installed, |at, part| at.join(part));
    if program.is_file() {
        Ok(program)
    } else {
        Err(format!("the package `{package}` has no `{path}`"))
    }
}

/// The file at `url`, if it is there.
fn file(url: &Url) -> Result<PathBuf, String> {
    let path = path_of(url)?;
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("`{}` is not there", path.display()))
    }
}

/// `path` once links are followed.
fn real(path: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(path).map_err(|error| format!("`{}`: {error}", path.display()))
}

fn path_of(url: &Url) -> Result<PathBuf, String> {
    url.to_file_path()
        .map_err(|()| format!("`{url}` is not on this computer"))
}
