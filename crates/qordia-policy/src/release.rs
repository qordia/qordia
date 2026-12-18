//! Releases of the runtime: the statement of every file of the runtime for each platform, which the
//! CLI checks before it keeps or starts a runtime. A release signs it as a desk is signed (see
//! [`jws`](crate::jws)), but its protected header names the runtime's version in `qordia.runtime`
//! and not a place, so neither signature passes for the other.

use qordia_core::Limit;
use qordia_types::runtime_release_v1::{PlatformRuntime, RuntimeRelease};
use semver::Version;
use serde_json::{Map, Value};

use crate::jws::{Detached, SigningKey};
use crate::runtime_files::check_listed;

/// The header parameter that names the version of the runtime a statement is of.
pub(crate) const RELEASE: &str = "qordia.runtime";

/// The platform of the runtime this computer runs, as a release's statement names it.
pub const RUNTIME_PLATFORM: &str = if cfg!(all(windows, target_arch = "aarch64")) {
    "win32-arm64"
} else if cfg!(windows) {
    "win32-x64"
} else if cfg!(target_os = "macos") {
    "darwin-universal"
} else {
    "linux-x64"
};

/// Why [`verify_release`] refuses a release.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseRefusal {
    /// It cannot be judged here, so it may be sound: the keys trusted here cannot be read or hold
    /// not the one that signed it, or it is in a form this build does not take, as a later
    /// release's may be.
    #[error("{0}")]
    Unknown(String),
    /// It is not the release it says: its signature is not of its statement, or it is of another
    /// version.
    #[error("{0}")]
    Invalid(String),
}

/// What a release that passed [`verify_release`] gives.
#[derive(Debug)]
pub struct VerifiedRelease {
    /// The files of the runtime for the platform asked for.
    pub runtime: PlatformRuntime,
    /// The earlier versions it withdraws.
    pub withdrawn: Vec<Version>,
}

/// What the release `statement` gives for `platform`, if `signature` is one of `keys`'s, a JSON Web
/// Key Set, over exactly `statement`, signed as `version`'s, and the statement is `version`'s too:
/// so an older release cannot pass for a newer one.
///
/// # Errors
///
/// Why the release is refused: the keys, the signature, or the statement, the files it lists and
/// the versions it withdraws.
pub fn verify_release(
    statement: &[u8],
    signature: &[u8],
    keys: &str,
    version: &Version,
    platform: &str,
) -> Result<VerifiedRelease, ReleaseRefusal> {
    let most = Limit::RuntimeStatementBytes;
    if most.check(statement.len()).is_err() {
        let why = format!("its statement is over {} bytes", most.max());
        return Err(ReleaseRefusal::Unknown(why));
    }
    let keys = key_set(keys).map_err(ReleaseRefusal::Unknown)?;
    let signed = Detached::parse(signature, statement, RELEASE)
        .map_err(|why| ReleaseRefusal::Unknown(format!("its signature: {why}")))?;
    match signed.signed_by(&keys) {
        None => {
            let kid = &signed.kid;
            return Err(ReleaseRefusal::Unknown(format!(
                "its signature is by the key {kid}, which is not trusted here"
            )));
        }
        Some(false) => {
            let why = "its signature is not of its statement".to_owned();
            return Err(ReleaseRefusal::Invalid(why));
        }
        Some(true) => {}
    }
    signed_release(statement, &signed.claim, version, platform)
}

/// What the release `statement`, signed as the runtime `claim`, gives for `platform`, if both
/// are `version`'s.
fn signed_release(
    statement: &[u8],
    claim: &str,
    version: &Version,
    platform: &str,
) -> Result<VerifiedRelease, ReleaseRefusal> {
    use ReleaseRefusal::{Invalid, Unknown};
    if claim != version.to_string() {
        let why = format!("it was signed as the runtime {claim}, not {version}");
        return Err(Invalid(why));
    }
    let release: RuntimeRelease = serde_json::from_slice(statement)
        .map_err(|error| Unknown(format!("its statement is not a runtime release's: {error}")))?;
    if release.version != version.to_string() {
        let listed = release.version;
        let why = format!("its statement is of the runtime {listed}, not {version}");
        return Err(Invalid(why));
    }
    let withdrawn = withdrawn(&release.withdrawn, version).map_err(Unknown)?;
    let runtime = platform_of(release, platform)
        .ok_or_else(|| Unknown(format!("it has no runtime for {platform}")))?;
    check_listed(&runtime).map_err(Unknown)?;
    Ok(VerifiedRelease { runtime, withdrawn })
}

/// The versions `listed`, each of a release before `version`.
fn withdrawn(listed: &[String], version: &Version) -> Result<Vec<Version>, String> {
    let most = Limit::RuntimeVersions;
    most.check(listed.len())
        .map_err(|_| format!("it withdraws over {} versions", most.max()))?;
    let earlier = |raw: &String| {
        let withdrawn = Version::parse(raw)
            .ok()
            .filter(|withdrawn| withdrawn < version);
        withdrawn.ok_or_else(|| format!("it withdraws {raw}, which is not an earlier version"))
    };
    listed.iter().map(earlier).collect()
}

/// The keys of the JSON Web Key Set `raw`.
fn key_set(raw: &str) -> Result<Vec<SigningKey>, String> {
    let set: Option<Map<String, Value>> = serde_json::from_str(raw).ok();
    let keys = set
        .as_ref()
        .and_then(|set| set.get("keys"))
        .and_then(Value::as_array);
    let keys = keys.ok_or("the keys trusted here are not a JSON Web Key Set")?;
    Limit::PolicyEntries
        .check(keys.len())
        .map_err(|_| format!("over {} keys are trusted here", Limit::PolicyEntries.max()))?;
    let parse = |key: &Value| {
        SigningKey::parse(&key.to_string()).map_err(|why| format!("a key trusted here: {why}"))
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

    fn version() -> Version {
        Version::parse(VERSION).unwrap()
    }

    /// The release of `statement`, signed as `VERSION`'s, verified as it.
    fn verified(statement: &[u8]) -> Result<VerifiedRelease, String> {
        let signature = signer().sign_release(statement, VERSION);
        verify_release(statement, &signature, &keys(), &version(), PLATFORM)
            .map_err(|refused| refused.to_string())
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
    fn refusal(statement: &[u8], signed_as: &str) -> ReleaseRefusal {
        let signature = signer().sign_release(statement, signed_as);
        let refused = verify_release(statement, &signature, &keys(), &version(), PLATFORM);
        refused.unwrap_err()
    }

    /// Why the release of `statement`, signed as `VERSION`, cannot be judged here.
    fn unknown(statement: &[u8]) -> String {
        match refusal(statement, VERSION) {
            ReleaseRefusal::Unknown(why) => why,
            invalid @ ReleaseRefusal::Invalid(_) => panic!("{invalid:?}"),
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_signed_statement_gives_its_platforms_files() {
        let statement = statement(VERSION, &files());
        let signature = signer().sign_release(&statement, VERSION);
        let release =
            verify_release(&statement, &signature, &keys(), &version(), PLATFORM).unwrap();
        assert_eq!(release.runtime.program, "qordia-shell.exe");
        assert_eq!(release.runtime.files.len(), 2);
        assert_eq!(release.withdrawn, Vec::<Version>::new());
        let other = verify_release(
            &statement,
            &signature,
            &keys(),
            &version(),
            "darwin-universal",
        );
        assert!(
            other
                .unwrap_err()
                .to_string()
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
        let error = verify_release(&changed, &signature, &keys(), &version(), PLATFORM);
        let why = "its signature is not of its statement".to_owned();
        assert_eq!(error.unwrap_err(), ReleaseRefusal::Invalid(why));
        let why = "it was signed as the runtime 1.2.2, not 1.2.3".to_owned();
        assert_eq!(refusal(&signed, "1.2.2"), ReleaseRefusal::Invalid(why));
        let older = statement("1.2.2", &files());
        let why = "its statement is of the runtime 1.2.2, not 1.2.3".to_owned();
        assert_eq!(refusal(&older, VERSION), ReleaseRefusal::Invalid(why));
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn only_a_trusted_key_signing_a_release_passes() {
        let statement = statement(VERSION, &files());
        let stranger = Signer::new("stranger", 4)
            .unwrap()
            .sign_release(&statement, VERSION);
        let error = verify_release(&statement, &stranger, &keys(), &version(), PLATFORM);
        let why = "its signature is by the key stranger, which is not trusted here".to_owned();
        assert_eq!(error.unwrap_err(), ReleaseRefusal::Unknown(why));
        let desk = signer().sign(&statement, "https://desks.acme.example/");
        let error = verify_release(&statement, &desk, &keys(), &version(), PLATFORM).unwrap_err();
        assert!(
            matches!(&error, ReleaseRefusal::Unknown(why) if why.contains("crit")),
            "{error}"
        );
        let release = signer().sign_release(&statement, VERSION);
        assert!(
            Signature::parse(&release, &statement)
                .unwrap_err()
                .contains("crit")
        );
        // With no key, or none that can be read, nothing is judged.
        for keys in [
            "[]",
            "{}",
            "{\"keys\":[{\"kty\":\"RSA\"}]}",
            "{\"keys\":[]}",
        ] {
            let signature = signer().sign_release(&statement, VERSION);
            let refused = verify_release(&statement, &signature, keys, &version(), PLATFORM);
            assert!(matches!(refused, Err(ReleaseRefusal::Unknown(_))), "{keys}");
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
            let error = unknown(&statement(VERSION, &listed));
            assert!(error.contains(why), "{listed}: {error}");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
    fn a_release_withdraws_only_earlier_versions() {
        let withdrawing = |withdrawn: Value| {
            let mut release: Value = serde_json::from_slice(&statement(VERSION, &files())).unwrap();
            release["withdrawn"] = withdrawn;
            verified(&serde_json::to_vec(&release).unwrap())
        };
        let release = withdrawing(json!(["1.2.2", "0.9.0-rc.1"])).unwrap();
        let listed: Vec<String> = release.withdrawn.iter().map(ToString::to_string).collect();
        assert_eq!(listed, ["1.2.2", "0.9.0-rc.1"]);
        for withdrawn in ["1.2.3", "2.0.0", "^1.0"] {
            let error = withdrawing(json!([withdrawn])).unwrap_err();
            let why = format!("it withdraws {withdrawn}, which is not an earlier version");
            assert_eq!(error, why);
        }
        let many: Vec<String> = (0..=Limit::RuntimeVersions.max())
            .map(|at| format!("0.0.{at}"))
            .collect();
        assert!(withdrawing(json!(many)).unwrap_err().contains("over"));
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
        let check = verified;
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
