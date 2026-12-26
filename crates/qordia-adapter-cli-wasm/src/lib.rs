//! What `@qordia/cli` checks as the runtime's own code does, compiled to WebAssembly: a release of
//! the runtime, by `qordia-policy`, its package's `.tgz`, by `qordia-modules`, and a desk's
//! manifest, its names and versions, by `qordia-manifest`. Only strings and bytes cross the
//! boundary, so all of it runs in native tests.
#![forbid(unsafe_code)]

mod desk;
mod policy;

use qordia_core::{AppId, AppKey, Limit};
use qordia_modules::tgz_files_within;
use qordia_policy::{
    Check, FoundFile, RUNTIME_FOLDER, SIGNATURE_FILE, STATEMENT_FILE, WEBVIEW2_MINIMUM,
    check_webview2,
};
use url::Url;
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

/// Qordia's own modules, which a desk whose manifest lists no `modules` gets.
#[wasm_bindgen(js_name = ownModules)]
#[must_use]
pub fn own_modules() -> Vec<String> {
    qordia_manifest::FIRST_PARTY.map(str::to_owned).into()
}

/// Whether `raw` is one version, exactly, as a desk's `runtime.version` names it.
#[wasm_bindgen(js_name = isExactVersion)]
#[must_use]
pub fn is_exact_version(raw: &str) -> bool {
    qordia_manifest::is_exact_version(raw)
}

/// The name of the tool that `intent` of the app `app_id` is, for agents, if `app_id` may be an app's.
#[wasm_bindgen(js_name = intentTool)]
#[must_use]
pub fn intent_tool(app_id: &str, intent: &str) -> Option<String> {
    let key = AppId::parse(app_id).and_then(|id| AppKey::of(&id)).ok()?;
    Some(qordia_manifest::intent_tool(&key, intent))
}

/// JSON: the desk's manifest `bytes`, read as the runtime reads it from `location`:
/// `{ "issues", "id", "name", "local", "packages", "unreachable" }`, its problems, each by its JSON
/// path, or else its id and name, the files and folders of this computer it names, the npm packages
/// it needs that the runtime does not hold, and the endpoints its agents may not reach from there.
///
/// # Errors
///
/// When `location` is not a URL.
#[wasm_bindgen(js_name = checkDesk)]
pub fn check_desk(bytes: &[u8], location: &str) -> Result<String, String> {
    let desk = desk::desk(bytes, &url(location)?);
    serde_json::to_string(&desk).map_err(|error| error.to_string())
}

fn url(location: &str) -> Result<Url, String> {
    Url::parse(location).map_err(|error| format!("`{location}` is not a URL: {error}"))
}

/// JSON: the problems of the module manifest `bytes`, read as the runtime reads it from `location`,
/// each `{ "path", "problem", "fix" }`.
///
/// # Errors
///
/// When `location` is not a URL.
#[wasm_bindgen(js_name = checkModule)]
pub fn check_module(bytes: &[u8], location: &str) -> Result<String, String> {
    let issues = desk::module_issues(bytes, &url(location)?);
    serde_json::to_string(&issues).map_err(|error| error.to_string())
}

/// JSON: the machine policy `bytes`, read as the computer's: `{ "issues", "settings" }`, its
/// problems, each at its setting, and each setting it sets, `{ "name", "description" }`.
///
/// # Errors
///
/// Never, as what it writes is always JSON.
#[wasm_bindgen(js_name = checkPolicy)]
pub fn check_policy(bytes: &[u8]) -> Result<String, String> {
    serde_json::to_string(&policy::policy(bytes)).map_err(|error| error.to_string())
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

/// What the runtime says of WebView2 at `version`, or of none, if it cannot show the desk's windows.
#[wasm_bindgen(js_name = webview2Problem)]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "wasm-bindgen takes an optional string only as `Option<String>`"
)]
pub fn webview2_problem(version: Option<String>) -> Option<String> {
    let checked = check_webview2(version.as_deref(), WEBVIEW2_MINIMUM);
    checked.err().map(|refusal| refusal.to_string())
}

/// The names a kept runtime's folder holds: its statement, the statement's signature, and the
/// folder of its files.
#[wasm_bindgen(js_name = runtimeLayout)]
#[must_use]
pub fn runtime_layout() -> Vec<String> {
    let names = [STATEMENT_FILE, SIGNATURE_FILE, RUNTIME_FOLDER];
    names.map(str::to_owned).to_vec()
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
    let version = semver::Version::parse(version)
        .map_err(|_| format!("{version} is not one version, exactly"))?;
    let release = qordia_policy::verify_release(statement, signature, keys, &version, platform)
        .map_err(|refused| refused.to_string())?;
    serde_json::to_string(&release.runtime).map_err(|error| error.to_string())
}

/// Fails unless `found`, the JSON of the files in a runtime's folder, each `{ "path", "bytes" }`
/// with its `"sha256"` if it was hashed, is exactly what `runtime`, the JSON `verifyRelease` gave,
/// lists. To `keep` it, each file must be hashed.
///
/// # Errors
///
/// What is not as the release signed it.
#[wasm_bindgen(js_name = checkRuntimeFiles)]
pub fn check_runtime_files(runtime: &str, found: &str, keep: bool) -> Result<(), String> {
    let runtime = serde_json::from_str(runtime).map_err(|error| error.to_string())?;
    let found: Vec<FoundFile> = serde_json::from_str(found).map_err(|error| error.to_string())?;
    let check = if keep { Check::Keep } else { Check::Start };
    qordia_policy::check_runtime_files(&runtime, &found, check)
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
    use serde_json::Value;

    use super::*;

    /// The string at `key` of each object of the JSON array `list`.
    pub(crate) fn strings<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
        let items = list.as_array().unwrap().iter();
        items.map(|item| item[key].as_str().unwrap()).collect()
    }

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
        let ranged = verify_release(statement.as_bytes(), &signature, &keys, "^1", "linux-x64");
        assert!(ranged.unwrap_err().contains("not one version"));
        assert_eq!(runtime_limits().files, Limit::RuntimeFiles.max());
    }

    #[test]
    fn a_runtimes_folder_is_checked_against_its_json() {
        let hash = "a".repeat(64);
        let runtime =
            format!(r#"{{"program":"q","files":[{{"path":"q","bytes":1,"sha256":"{hash}"}}]}}"#);
        let measured = r#"[{"path":"q","bytes":1}]"#;
        assert!(check_runtime_files(&runtime, measured, false).is_ok());
        assert!(check_runtime_files(&runtime, measured, true).is_err());
        let hashed = format!(r#"[{{"path":"q","bytes":1,"sha256":"{hash}"}}]"#);
        assert!(check_runtime_files(&runtime, &hashed, true).is_ok());
        assert!(check_runtime_files(&runtime, "{}", false).is_err());
    }

    #[test]
    fn names_and_versions_are_checked_as_a_manifest_is() {
        assert!(is_platform_id("my-desk") && !is_platform_id("my-desk-") && !is_platform_id("My"));
        assert!(is_module_id("my-desk.pricer") && !is_module_id(&"a".repeat(57)));
        assert!(is_exact_version("0.4.2") && !is_exact_version("^0.4.2"));
        assert!(own_modules().contains(&"@qordia/launcher".to_owned()));
    }
}
