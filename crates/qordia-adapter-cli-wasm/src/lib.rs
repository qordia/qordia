//! What `@qordia/cli` checks as the runtime's own code does, compiled to WebAssembly: a release of
//! the runtime, by `qordia-policy`, its package's `.tgz`, by `qordia-modules`, and the names and
//! versions a desk's manifest gives, by `qordia-manifest`. Only strings and bytes cross the
//! boundary, so all of it runs in native tests.
#![forbid(unsafe_code)]

use qordia_core::Limit;
use qordia_modules::tgz_files_within;
use wasm_bindgen::prelude::wasm_bindgen;

/// The most a release of the runtime may be, which the CLI downloads no more than.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug)]
pub struct RuntimeLimits {
    /// Most files of the runtime for one platform.
    pub files: usize,
    /// Most bytes of the runtime for one platform, and of its package's `.tgz`.
    pub bytes: usize,
    /// Most bytes of a release's statement.
    #[wasm_bindgen(js_name = statementBytes)]
    pub statement_bytes: usize,
    /// Most bytes of its signature.
    #[wasm_bindgen(js_name = signatureBytes)]
    pub signature_bytes: usize,
}

/// Whether `raw` may be a desk's `platform.id`.
#[wasm_bindgen(js_name = isPlatformId)]
#[must_use]
pub fn is_platform_id(raw: &str) -> bool {
    qordia_manifest::is_platform_id(raw)
}

/// Whether `raw` may be a module's id.
#[wasm_bindgen(js_name = isModuleId)]
#[must_use]
pub fn is_module_id(raw: &str) -> bool {
    qordia_manifest::is_module_id(raw)
}

/// Whether `raw` is one version, exactly, as a desk's `runtime.version` names it.
#[wasm_bindgen(js_name = isExactVersion)]
#[must_use]
pub fn is_exact_version(raw: &str) -> bool {
    qordia_manifest::is_exact_version(raw)
}

/// The limits of a release of the runtime.
#[wasm_bindgen(js_name = runtimeLimits)]
#[must_use]
pub fn runtime_limits() -> RuntimeLimits {
    RuntimeLimits {
        files: Limit::RuntimeFiles.max(),
        bytes: Limit::RuntimeBytes.max(),
        statement_bytes: Limit::RuntimeStatementBytes.max(),
        signature_bytes: Limit::SignatureBytes.max(),
    }
}

/// JSON: the files of `platform`'s runtime, `{ "program", "files" }`, if `signature` is a key's of
/// `keys`, a JSON Web Key Set, over `statement`, as the release of `version`.
///
/// # Errors
///
/// Why the release is refused.
#[wasm_bindgen(js_name = verifyRelease)]
pub fn verify_release(
    statement: &[u8],
    signature: &[u8],
    keys: &str,
    version: &str,
    platform: &str,
) -> Result<String, String> {
    let runtime = qordia_policy::verify_release(statement, signature, keys, version, platform)?;
    serde_json::to_string(&runtime).map_err(|error| error.to_string())
}

/// The files of a package's `.tgz`, each by its path in the package.
#[wasm_bindgen]
pub struct Tarball {
    files: Vec<(String, Vec<u8>)>,
}

#[wasm_bindgen]
impl Tarball {
    /// How many files it holds.
    #[must_use]
    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// The path of its file `at`, with `/` between folders.
    #[must_use]
    pub fn path(&self, at: usize) -> Option<String> {
        self.files.get(at).map(|(path, _)| path.clone())
    }

    /// The bytes of its file `at`.
    #[must_use]
    pub fn bytes(&self, at: usize) -> Option<Vec<u8>> {
        self.files.get(at).map(|(_, bytes)| bytes.clone())
    }
}

/// The files of the runtime's package, the `.tgz` `bytes`, within the runtime's limits.
///
/// # Errors
///
/// Why the `.tgz` is refused, as for a module's, but with the runtime's limits.
#[wasm_bindgen(js_name = readRuntimeTarball)]
pub fn read_runtime_tarball(bytes: &[u8]) -> Result<Tarball, String> {
    let files = tgz_files_within(bytes, Limit::RuntimeFiles, Limit::RuntimeBytes)?;
    Ok(Tarball { files })
}

#[cfg(test)]
mod tests {
    use qordia_modules::fakes::tgz;
    use qordia_policy::fakes::Signer;

    use super::*;

    #[test]
    fn a_runtimes_tgz_is_read_with_its_paths_in_the_package() {
        let packed = tgz(&[
            (b"package/runtime/qordia-shell.exe", b"MZ"),
            (b"package/package.json", b"{}"),
        ]);
        let tarball = read_runtime_tarball(&packed).unwrap();
        assert_eq!(tarball.count(), 2);
        assert_eq!(tarball.path(0).as_deref(), Some("runtime/qordia-shell.exe"));
        assert_eq!(tarball.bytes(0).as_deref(), Some(&b"MZ"[..]));
        assert_eq!(tarball.path(2), None);
        assert!(read_runtime_tarball(b"not a tgz").is_err());
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_release_gives_its_files_as_json() {
        let signer = Signer::new("k", 3).unwrap();
        let keys = format!("{{\"keys\":[{}]}}", signer.public_key());
        let hash = "a".repeat(64);
        let statement = format!(
            r#"{{"version":"1.0.0","platforms":{{"linux-x64":{{"program":"q","files":[{{"path":"q","bytes":1,"sha256":"{hash}"}}]}}}}}}"#
        );
        let signature = signer.sign_release(statement.as_bytes(), "1.0.0");
        let json = verify_release(
            statement.as_bytes(),
            &signature,
            &keys,
            "1.0.0",
            "linux-x64",
        );
        assert!(
            json.unwrap()
                .starts_with(r#"{"files":[{"bytes":1,"path":"q""#)
        );
        let refused = verify_release(
            statement.as_bytes(),
            &signature,
            &keys,
            "1.0.1",
            "linux-x64",
        );
        assert!(refused.unwrap_err().contains("1.0.0"));
        assert_eq!(runtime_limits().files, Limit::RuntimeFiles.max());
    }

    #[test]
    fn names_and_versions_are_checked_as_a_manifest_is() {
        assert!(is_platform_id("my-desk") && !is_platform_id("my-desk-") && !is_platform_id("My"));
        assert!(is_module_id("my-desk.pricer") && !is_module_id(&"a".repeat(57)));
        assert!(is_exact_version("0.4.2") && !is_exact_version("^0.4.2"));
    }
}
