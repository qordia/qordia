//! A program for the tests to start.

use qordia_manifest::{Native, NativePath, Takes};

/// The `node.exe` that is on the path.
pub(crate) fn node() -> String {
    let folders = std::env::var_os("PATH").unwrap();
    let mut files = std::env::split_paths(&folders).map(|folder| folder.join("node.exe"));
    let node = files.find(|file| file.is_file()).unwrap();
    node.to_str().unwrap().to_owned()
}

pub(crate) fn native(path: NativePath, arguments: &[&str]) -> Native {
    Native {
        path,
        arguments: arguments.iter().map(|&it| it.to_owned()).collect(),
        one: false,
        closes_with_desk: false,
        takes: Takes::Nothing,
    }
}
