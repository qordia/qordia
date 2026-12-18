//! Releases of the runtime: the statement of every file of the runtime for each platform, which the
//! CLI checks before it keeps or starts a runtime. A release signs it as a desk is signed (see
//! [`jws`](crate::jws)), but its protected header names the runtime's version in `qordia.runtime`
//! and not a place, so neither signature passes for the other.

use std::collections::BTreeSet;

use qordia_core::Limit;
use qordia_manifest::is_plain_path;
use qordia_types::runtime_release_v1::{PlatformRuntime, RuntimeRelease};
use serde_json::{Map, Value};

use crate::jws::{Detached, SigningKey};

/// The header parameter that names the version of the runtime a statement is of.
pub(crate) const RELEASE: &str = "qordia.runtime";

/// The files of `platform`'s runtime that `statement` lists, if `signature` is one of `keys`'s,
/// a JSON Web Key Set, over exactly `statement`, signed as `version`'s, and the statement is
/// `version`'s too: so an older release cannot pass for a newer one.
///
/// # Errors
///
/// Why the release is refused: the keys, the signature, or the statement and the files it lists.
pub fn verify_release(
    statement: &[u8],
    signature: &[u8],
    keys: &str,
    version: &str,
    platform: &str,
) -> Result<PlatformRuntime, String> {
    let most = Limit::RuntimeStatementBytes;
    most.check(statement.len())
        .map_err(|_| format!("its statement is over {} bytes", most.max()))?;
    let keys = key_set(keys)?;
    let signed = Detached::parse(signature, statement, RELEASE)
        .map_err(|why| format!("its signature: {why}"))?;
    match signed.signed_by(&keys) {
        None => {
            let kid = &signed.kid;
            return Err(format!(
                "its signature is by the key {kid}, which this CLI does not trust"
            ));
        }
        Some(false) => return Err("its signature is not of its statement".to_owned()),
        Some(true) => {}
    }
    if signed.claim != version {
        return Err(format!(
            "it was signed as the runtime {}, not {version}",
            signed.claim
        ));
    }
    let release: RuntimeRelease = serde_json::from_slice(statement)
        .map_err(|error| format!("its statement is not a runtime release's: {error}"))?;
    if release.version != version {
        let listed = release.version;
        return Err(format!(
            "its statement is of the runtime {listed}, not {version}"
        ));
    }
    let runtime = platform_of(release, platform)
        .ok_or_else(|| format!("it has no runtime for {platform}"))?;
    check_files(&runtime)?;
    Ok(runtime)
}

/// The keys of the JSON Web Key Set `raw`.
fn key_set(raw: &str) -> Result<Vec<SigningKey>, String> {
    let set: Option<Map<String, Value>> = serde_json::from_str(raw).ok();
    let keys = set
        .as_ref()
        .and_then(|set| set.get("keys"))
        .and_then(Value::as_array);
    let keys = keys.ok_or("the keys the CLI trusts are not a JSON Web Key Set")?;
    Limit::PolicyEntries
        .check(keys.len())
        .map_err(|_| format!("the CLI trusts over {} keys", Limit::PolicyEntries.max()))?;
    let parse = |key: &Value| {
        SigningKey::parse(&key.to_string()).map_err(|why| format!("a key the CLI trusts: {why}"))
    };
    keys.iter().map(parse).collect()
}

fn platform_of(release: RuntimeRelease, platform: &str) -> Option<PlatformRuntime> {
    let platforms = release.platforms;
    match platform {
        "win32-x64" => platforms.win32_x64,
        "win32-arm64" => platforms.win32_arm64,
        "darwin-universal" => platforms.darwin_universal,
        "linux-x64" => platforms.linux_x64,
        _ => None,
    }
}

/// Fails unless `runtime` lists at most [`Limit::RuntimeFiles`] files, each once, by a plain path in
/// its folder, with its SHA-256 hash, together at most [`Limit::RuntimeBytes`], its program among
/// them. "Once" is as a folder that does not tell capitals from small letters sees it.
fn check_files(runtime: &PlatformRuntime) -> Result<(), String> {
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
    use serde_json::json;

    use super::*;
    use crate::fakes::Signer;
    use crate::jws::Signature;

    const VERSION: &str = "1.2.3";
    const PLATFORM: &str = "win32-x64";
    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn signer() -> Signer {
        Signer::new("release-2026", 9).unwrap()
    }

    fn keys() -> String {
        format!("{{\"keys\":[{}]}}", signer().public_key())
    }

    fn statement(version: &str, files: &Value) -> Vec<u8> {
        let runtime = json!({ "program": "qordia-shell.exe", "files": files });
        let release = json!({ "version": version, "platforms": { PLATFORM: runtime } });
        serde_json::to_vec_pretty(&release).unwrap()
    }

    fn files() -> Value {
        json!([
            { "path": "modules/@qordia/dock/index.js", "bytes": 4, "sha256": HASH },
            { "path": "qordia-shell.exe", "bytes": 10, "sha256": HASH, "executable": true },
        ])
    }

    /// Why the release of `statement`, signed as `signed_as`, is refused as `VERSION`'s.
    fn refusal(statement: &[u8], signed_as: &str) -> String {
        let signature = signer().sign_release(statement, signed_as);
        verify_release(statement, &signature, &keys(), VERSION, PLATFORM).unwrap_err()
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_signed_statement_gives_its_platforms_files() {
        let statement = statement(VERSION, &files());
        let signature = signer().sign_release(&statement, VERSION);
        let runtime = verify_release(&statement, &signature, &keys(), VERSION, PLATFORM).unwrap();
        assert_eq!(runtime.program, "qordia-shell.exe");
        assert_eq!(runtime.files.len(), 2);
        let other = verify_release(&statement, &signature, &keys(), VERSION, "darwin-universal");
        assert!(
            other
                .unwrap_err()
                .contains("no runtime for darwin-universal")
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_statement_changed_or_of_another_version_is_refused() {
        let signed = statement(VERSION, &files());
        let signature = signer().sign_release(&signed, VERSION);
        let changed = statement(
            VERSION,
            &json!([{ "path": "qordia-shell.exe", "bytes": 11, "sha256": HASH }]),
        );
        let error = verify_release(&changed, &signature, &keys(), VERSION, PLATFORM).unwrap_err();
        assert!(error.contains("not of its statement"), "{error}");
        assert!(refusal(&signed, "1.2.2").contains("signed as the runtime 1.2.2"));
        let older = statement("1.2.2", &files());
        assert!(refusal(&older, VERSION).contains("statement is of the runtime 1.2.2"));
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn only_a_trusted_key_signing_a_release_passes() {
        let statement = statement(VERSION, &files());
        let stranger = Signer::new("stranger", 4)
            .unwrap()
            .sign_release(&statement, VERSION);
        let error = verify_release(&statement, &stranger, &keys(), VERSION, PLATFORM).unwrap_err();
        assert!(error.contains("which this CLI does not trust"), "{error}");
        let desk = signer().sign(&statement, "https://desks.acme.example/");
        let error = verify_release(&statement, &desk, &keys(), VERSION, PLATFORM).unwrap_err();
        assert!(error.contains("crit"), "{error}");
        let release = signer().sign_release(&statement, VERSION);
        assert!(
            Signature::parse(&release, &statement)
                .unwrap_err()
                .contains("crit")
        );
        for keys in ["[]", "{}", "{\"keys\":[{\"kty\":\"RSA\"}]}"] {
            let signature = signer().sign_release(&statement, VERSION);
            assert!(verify_release(&statement, &signature, keys, VERSION, PLATFORM).is_err());
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn each_file_is_listed_once_by_a_plain_path_with_its_hash() {
        let file = |path: &str, bytes: i64, sha256: &str| json!({ "path": path, "bytes": bytes, "sha256": sha256 });
        let program = file("qordia-shell.exe", 1, HASH);
        for (listed, why) in [
            (
                json!([program, file("../evil.dll", 1, HASH)]),
                "not a plain path",
            ),
            (
                json!([
                    program,
                    file("Modules/a.js", 1, HASH),
                    file("modules/A.js", 1, HASH)
                ]),
                "twice",
            ),
            (
                json!([program, file("a.js", 1, &HASH.to_uppercase())]),
                "SHA-256",
            ),
            (json!([program, file("a.js", -1, HASH)]), "negative"),
            (
                json!([file("a.js", 1, HASH)]),
                "program qordia-shell.exe is not among",
            ),
        ] {
            let error = refusal(&statement(VERSION, &listed), VERSION);
            assert!(error.contains(why), "{listed}: {error}");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_release_has_limits() {
        let most = Limit::RuntimeFiles.max();
        let many = |count: usize| {
            let mut listed =
                vec![json!({ "path": "qordia-shell.exe", "bytes": 1, "sha256": HASH })];
            listed.extend(
                (1..count)
                    .map(|at| json!({ "path": format!("{at}.js"), "bytes": 1, "sha256": HASH })),
            );
            statement(VERSION, &Value::from(listed))
        };
        let signed = |statement: &[u8]| signer().sign_release(statement, VERSION);
        let check = |statement: &[u8]| {
            verify_release(statement, &signed(statement), &keys(), VERSION, PLATFORM)
        };
        assert!(check(&many(most)).is_ok());
        assert!(check(&many(most + 1)).unwrap_err().contains("files"));
        let half = i64::try_from(Limit::RuntimeBytes.max() / 2).unwrap();
        let big = |extra: i64| {
            let listed = json!([
                { "path": "qordia-shell.exe", "bytes": half, "sha256": HASH },
                { "path": "a.js", "bytes": half + extra, "sha256": HASH },
            ]);
            statement(VERSION, &listed)
        };
        assert!(check(&big(0)).is_ok());
        assert!(check(&big(1)).unwrap_err().contains("bytes"));
        let mut padded = statement(VERSION, &files());
        padded.resize(Limit::RuntimeStatementBytes.max() + 1, b' ');
        assert!(check(&padded).unwrap_err().contains("over"));
    }
}
