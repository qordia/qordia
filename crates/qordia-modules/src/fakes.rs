//! Module listings for tests in any crate.
//!
//! Enable with `qordia-modules = { workspace = true, features = ["fakes"] }`.

use std::collections::BTreeMap;

use qordia_manifest::{ModuleEntry, ModuleSource};

use crate::{Listed, Module};

/// `module`, listed from the package named as its id, with no ceiling, settings or hotkeys.
#[must_use]
pub fn listed(module: Module) -> Listed {
    let entry = ModuleEntry {
        source: ModuleSource::Package(module.id.to_string()),
        permissions: None,
        settings: serde_json::Map::new(),
        hotkeys: BTreeMap::new(),
    };
    Listed { entry, module }
}

/// A `.tgz` of `files`, each at its path as given, which may be any bytes a tar header holds: at
/// most 100.
#[cfg(feature = "tgz")]
#[must_use]
pub fn tgz(files: &[(&[u8], &[u8])]) -> Vec<u8> {
    use flate2::Compression;
    use flate2::write::GzEncoder;

    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    for (path, data) in files {
        let mut header = tar::Header::new_gnu();
        if let Some(name) = header.as_old_mut().name.get_mut(..path.len()) {
            name.copy_from_slice(path);
        }
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(u64::try_from(data.len()).unwrap_or(u64::MAX));
        header.set_cksum();
        builder.append(&header, *data).unwrap_or_default();
    }
    builder
        .into_inner()
        .and_then(GzEncoder::finish)
        .unwrap_or_default()
}

/// A `.tgz` of `files`, by path, as npm packs a package: each in the folder `package`.
#[cfg(feature = "tgz")]
#[must_use]
pub fn packed(files: &[(&str, &[u8])]) -> Vec<u8> {
    let paths: Vec<String> = files
        .iter()
        .map(|(path, _)| format!("package/{path}"))
        .collect();
    let files: Vec<(&[u8], &[u8])> = paths
        .iter()
        .zip(files)
        .map(|(path, (_, data))| (path.as_bytes(), *data))
        .collect();
    tgz(&files)
}
