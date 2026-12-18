//! Whether the folder of a runtime holds what its release signed, which the CLI checks through
//! WebAssembly when it keeps a runtime and each time it starts one (ADR 0021).

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::Limit;
use qordia_manifest::is_plain_path;
use qordia_types::runtime_release_v1::{PlatformRuntime, RuntimeFile};
use serde::Deserialize;

/// The release's statement, beside the folder of its runtime, as a runtime's npm package, the
/// CLI's cache, the launcher and an installer each keep it.
pub const STATEMENT_FILE: &str = "qordia-runtime.json";

/// The statement's signature, beside it.
pub const SIGNATURE_FILE: &str = "qordia-runtime.json.jws";

/// The folder of the runtime's files, beside its statement.
pub const RUNTIME_FOLDER: &str = "runtime";

/// A file found in the folder of a runtime.
#[derive(Debug, Deserialize)]
pub struct FoundFile {
    /// Its path in the folder, with `/` between folders.
    pub path: String,
    /// Its size.
    pub bytes: u64,
    /// Its SHA-256 in lowercase hex, if it was hashed.
    pub sha256: Option<String>,
}

/// Why a runtime's folder is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// To keep it: every file must be hashed, as nothing checked its bytes before.
    Keep,
    /// To start it, once kept: the sizes, and the hashes of the files that were hashed.
    Start,
}

/// Fails unless `found` is exactly the files `runtime` lists, each of the size it lists and, where
/// it was hashed, of its hash. To [`Check::Keep`] it, each must be hashed.
///
/// # Errors
///
/// What is not as signed: a file the release did not sign, one of another size or hash, one not
/// hashed when it is kept, or one it signed that is missing.
pub fn check_runtime_files(
    runtime: &PlatformRuntime,
    found: &[FoundFile],
    check: Check,
) -> Result<(), String> {
    Limit::RuntimeFiles
        .check(found.len())
        .map_err(|_| format!("it holds over {} files", Limit::RuntimeFiles.max()))?;
    let mut signed: BTreeMap<&str, &RuntimeFile> = runtime
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    for file in found {
        let path = &file.path;
        let expected = signed
            .remove(path.as_str())
            .ok_or_else(|| format!("it holds {path}, which its release did not sign"))?;
        let size = u64::try_from(expected.bytes).ok();
        let hash = file.sha256.as_ref();
        if hash.is_none() && check == Check::Keep {
            return Err(format!("{path} was not hashed, so it cannot be kept"));
        }
        if size != Some(file.bytes) || hash.is_some_and(|hash| *hash != expected.sha256) {
            return Err(format!("{path} is not the file its release signed"));
        }
    }
    match signed.keys().next() {
        Some(missing) => Err(format!("it lacks {missing}")),
        None => Ok(()),
    }
}

/// Fails unless `runtime` lists at most [`Limit::RuntimeFiles`] files, each once, by a plain path in
/// its folder, with its SHA-256 hash, together at most [`Limit::RuntimeBytes`], its program among
/// them. "Once" is as a folder that does not tell capitals from small letters sees it.
pub(crate) fn check_listed(runtime: &PlatformRuntime) -> Result<(), String> {
    let files = &runtime.files;
    Limit::RuntimeFiles
        .check(files.len())
        .map_err(|_| format!("it lists over {} files", Limit::RuntimeFiles.max()))?;
    let mut seen = BTreeSet::new();
    let mut total = 0_u64;
    for file in files {
        let path = &file.path;
        if !is_plain_path(path) {
            let shown = path.escape_debug();
            return Err(format!(
                "it lists `{shown}`, which is not a plain path in its folder"
            ));
        }
        if !seen.insert(path.to_lowercase()) {
            return Err(format!("it lists {path} twice"));
        }
        if !is_sha256(&file.sha256) {
            return Err(format!(
                "its hash of {path} is not SHA-256 in lowercase hex"
            ));
        }
        let bytes =
            u64::try_from(file.bytes).map_err(|_| format!("its size of {path} is negative"))?;
        total = total.saturating_add(bytes);
    }
    let most = u64::try_from(Limit::RuntimeBytes.max()).unwrap_or(u64::MAX);
    if total > most {
        return Err(format!("its files are over {most} bytes"));
    }
    if !files.iter().any(|file| file.path == runtime.program) {
        return Err(format!(
            "its program {} is not among its files",
            runtime.program
        ));
    }
    Ok(())
}

fn is_sha256(hex: &str) -> bool {
    hex.len() == 64
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn runtime(sizes: &[u64]) -> PlatformRuntime {
        let files = sizes.iter().enumerate().map(|(at, bytes)| RuntimeFile {
            path: format!("{at}.js"),
            bytes: i64::try_from(*bytes).unwrap(),
            sha256: HASH.to_owned(),
            executable: None,
        });
        PlatformRuntime {
            program: "0.js".to_owned(),
            files: files.collect(),
        }
    }

    fn found(runtime: &PlatformRuntime, hashed: bool) -> Vec<FoundFile> {
        let found = runtime.files.iter().map(|file| FoundFile {
            path: file.path.clone(),
            bytes: u64::try_from(file.bytes).unwrap(),
            sha256: hashed.then(|| file.sha256.clone()),
        });
        found.collect()
    }

    #[test]
    fn a_file_changed_added_or_missing_is_told() {
        let runtime = runtime(&[3, 4]);
        let mut changed = found(&runtime, true);
        changed[1].sha256 = Some(HASH.replace('0', "f"));
        let error = check_runtime_files(&runtime, &changed, Check::Start).unwrap_err();
        assert_eq!(error, "1.js is not the file its release signed");
        let mut added = found(&runtime, false);
        added.push(FoundFile {
            path: "evil.dll".to_owned(),
            bytes: 1,
            sha256: None,
        });
        let error = check_runtime_files(&runtime, &added, Check::Start).unwrap_err();
        assert_eq!(error, "it holds evil.dll, which its release did not sign");
        let missing = &found(&runtime, true)[..1];
        let error = check_runtime_files(&runtime, missing, Check::Keep).unwrap_err();
        assert_eq!(error, "it lacks 1.js");
    }

    #[test]
    fn only_a_folder_hashed_whole_is_kept() {
        let runtime = runtime(&[3, 4]);
        assert!(check_runtime_files(&runtime, &found(&runtime, true), Check::Keep).is_ok());
        let error = check_runtime_files(&runtime, &found(&runtime, false), Check::Keep);
        assert_eq!(
            error.unwrap_err(),
            "0.js was not hashed, so it cannot be kept"
        );
    }

    #[test]
    fn a_folder_of_too_many_files_is_refused() {
        let runtime = runtime(&[1]);
        let many: Vec<FoundFile> = (0..=Limit::RuntimeFiles.max())
            .map(|at| FoundFile {
                path: format!("{at}.js"),
                bytes: 1,
                sha256: None,
            })
            .collect();
        assert!(
            check_runtime_files(&runtime, &many, Check::Start)
                .unwrap_err()
                .contains("over")
        );
    }

    proptest! {
        /// A folder passes exactly when it holds every signed file at its size, whether or not it
        /// was hashed, in any order.
        #[test]
        fn only_the_signed_files_at_their_sizes_pass(
            sizes in prop::collection::vec(0_u64..1_000, 1..20),
            hashed: bool,
            shift in any::<prop::sample::Index>(),
            grow: bool,
        ) {
            let runtime = runtime(&sizes);
            let mut found = found(&runtime, hashed);
            let at = shift.index(found.len());
            found.rotate_left(at);
            found[0].bytes += u64::from(grow);
            prop_assert_eq!(check_runtime_files(&runtime, &found, Check::Start).is_ok(), !grow);
        }
    }
}
