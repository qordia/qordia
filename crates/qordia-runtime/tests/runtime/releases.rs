//! The runtimes a computer keeps: which opens a desk, fetched and checked first, the update check,
//! a crash, a rollback and the cleanup.

use qordia_core::fakes::FakeClock;
use qordia_core::{Timestamp, hex};
use qordia_modules::fakes::packed;
use qordia_policy::fakes::Signer;
use qordia_releases::fakes::MemoryStore;
use qordia_releases::{Keeper, Kept, Release, ReleaseFile, RuntimeStore};
use qordia_runtime::{Opened, Releases, Runtimes, release_rules};
use qordia_types::policy_v1::{UpdateChannel, UpdateMode};
use semver::Version;
use serde_json::json;
use sha2::{Digest, Sha256};
use url::Url;

use crate::loading::{machine_policy, unmanaged};
use crate::support::now;
use crate::trusting::Served;

const PLATFORM: &str = "win32-x64";
const RELEASES: &str = "https://releases.example/download/";
pub(crate) const CHANNELS: &str = "https://qordia.example/releases/";
pub(crate) const PROGRAM: &[u8] = b"MZ the runtime";
pub(crate) const HOUR: u64 = 60 * 60 * 1000;

pub(crate) fn version(raw: &str) -> Version {
    Version::parse(raw).unwrap()
}

/// A release's statement, its signature and its package's `.tgz`.
pub(crate) struct Built {
    pub(crate) version: Version,
    statement: Vec<u8>,
    signature: Vec<u8>,
    tarball: Vec<u8>,
}

/// The release of `raw`, withdrawing `withdrawn`, signed by the key of `seed`: [`keys`] trusts
/// only 7's.
pub(crate) fn built(raw: &str, withdrawn: &[&str], seed: u8) -> Built {
    let sha256 = hex(&Sha256::digest(PROGRAM));
    let file = json!({"path": "qordia.exe", "bytes": PROGRAM.len(), "sha256": sha256,
        "executable": true});
    let runtime = json!({"program": "qordia.exe", "files": [file]});
    let release = json!({"version": raw, "withdrawn": withdrawn, "platforms": {PLATFORM: runtime}});
    let statement = release.to_string().into_bytes();
    let signer = Signer::new(&format!("release-{seed}"), seed).unwrap();
    let signature = signer.sign_release(&statement, raw);
    Built {
        version: version(raw),
        statement,
        signature,
        tarball: packed(&[("runtime/qordia.exe", PROGRAM)]),
    }
}

fn keys() -> String {
    format!(
        r#"{{"keys":[{}]}}"#,
        Signer::new("release-7", 7).unwrap().public_key()
    )
}

/// `built` as a copy holds it, its program holding `program`.
pub(crate) fn copy_of(built: &Built, program: &[u8]) -> Release {
    let file = ReleaseFile {
        path: "qordia.exe".to_owned(),
        bytes: program.to_vec(),
        executable: true,
    };
    Release {
        version: built.version.clone(),
        statement: built.statement.clone(),
        signature: built.signature.clone(),
        files: vec![file],
    }
}

/// `served`, serving `built` too.
pub(crate) fn serving(served: Served, built: &Built) -> Served {
    let at = format!("{RELEASES}v{}/", built.version);
    let name = format!("{at}qordia-runtime-{}.json", built.version);
    let tarball = format!("{at}qordia-runtime-{PLATFORM}-{}.tgz", built.version);
    let served = served.page(&format!("{name}.jws"), &built.signature);
    served
        .page(&name, &built.statement)
        .page(&tarball, &built.tarball)
}

/// What `run` gives with the runtimes `store` keeps, `served` serves, and `clock`'s time.
pub(crate) fn with_releases<R>(
    (store, served, clock): (&MemoryStore, &Served, &FakeClock),
    run: impl FnOnce(&Releases<'_, MemoryStore, Served>) -> R,
) -> R {
    let keys = keys();
    // Without its last `/`, the folder of releases is still a folder.
    let releases = RELEASES.trim_end_matches('/');
    let [releases, channels] = [releases, CHANNELS].map(|url| Url::parse(url).unwrap());
    let runtimes = Runtimes {
        store,
        clock,
        keys: &keys,
        platform: PLATFORM,
    };
    run(&Releases {
        runtimes,
        fetch: served,
        releases: &releases,
        channels: &channels,
    })
}

/// What opening a desk that pins `pin` gives, without policy.
pub(crate) fn open(store: &MemoryStore, served: &Served, pin: Option<&str>) -> Opened {
    let policies = unmanaged();
    let rules = release_rules(&policies, UpdateMode::Managed);
    let (pin, clock) = (pin.map(version), FakeClock::new(Timestamp::EPOCH));
    let open = |releases: &Releases<'_, _, _>| now(releases.open(pin.as_ref(), &rules));
    with_releases((store, served, &clock), open).unwrap()
}

pub(crate) fn started(opened: &Opened) -> (String, Keeper) {
    let start = opened.start.as_ref().unwrap();
    assert_eq!(start.program, "qordia.exe");
    (start.kept.version.to_string(), start.kept.keeper)
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_pinned_release_is_fetched_verified_and_kept_then_runs() {
    let store = MemoryStore::new(Vec::new());
    let served = serving(Served::default(), &built("1.1.0", &["1.0.0"], 7));
    let opened = open(&store, &served, Some("1.1.0"));
    assert_eq!(started(&opened), ("1.1.0".to_owned(), Keeper::User));
    assert_eq!(opened.warnings, Vec::<String>::new());
    let facts = store.facts(UpdateChannel::Stable).unwrap();
    assert!(facts.verified.contains_key(&version("1.1.0")));
    assert!(facts.bad.contains(&version("1.0.0")));

    // Kept, it runs without a fetch.
    let asked = served.asked().len();
    assert_eq!(started(&open(&store, &served, Some("1.1.0"))).0, "1.1.0");
    assert_eq!(served.asked().len(), asked);
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_release_that_fails_its_checks_is_not_kept() {
    let store = MemoryStore::new(Vec::new());
    let mut changed = built("1.1.0", &[], 7);
    changed.tarball = packed(&[("runtime/qordia.exe", b"MZ not the runtime")]);
    for (served, why) in [
        (
            serving(Served::default(), &changed),
            "is not the file its release signed",
        ),
        (
            serving(Served::default(), &built("1.1.0", &[], 9)),
            "release-9",
        ),
        (Served::default(), "status 404"),
    ] {
        let opened = open(&store, &served, Some("1.1.0"));
        let refused = opened.start.unwrap_err();
        assert!(
            refused.contains("could not be fetched, and no other"),
            "{refused}"
        );
        assert!(opened.warnings[0].contains(why), "{:?}", opened.warnings);
        assert_eq!(store.kept().unwrap(), Vec::<Kept>::new());
    }
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_kept_copy_that_fails_its_check_is_removed_or_passed_over() {
    let (old, new) = (built("1.0.0", &[], 7), built("1.1.0", &[], 7));
    let store = MemoryStore::new(Vec::new());
    store.keep(&copy_of(&new, b"MZ changed")).unwrap();
    let opened = open(&store, &serving(Served::default(), &new), Some("1.1.0"));
    assert_eq!(started(&opened), ("1.1.0".to_owned(), Keeper::User));
    assert!(opened.warnings[0].starts_with("Qordia 1.1.0 is removed, as"));

    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&new, b"MZ changed"));
    store.keep(&copy_of(&old, PROGRAM)).unwrap();
    let opened = open(&store, &Served::default(), None);
    assert_eq!(started(&opened), ("1.0.0".to_owned(), Keeper::User));
    assert!(opened.warnings[0].contains("passed over: install it again"));
    assert_eq!(store.kept().unwrap().len(), 2);

    // A copy that cannot be read is passed over, and kept.
    let store = MemoryStore::new(vec![Kept {
        version: version("1.1.0"),
        keeper: Keeper::User,
    }]);
    store.keep(&copy_of(&old, PROGRAM)).unwrap();
    let opened = open(&store, &Served::default(), None);
    assert_eq!(started(&opened).0, "1.0.0");
    assert!(
        opened.warnings[0].contains("cannot be read"),
        "{:?}",
        opened.warnings
    );
    assert_eq!(store.kept().unwrap().len(), 2);
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_copy_that_is_not_whole_is_removed_and_fetched_again_or_passed_over() {
    let new = built("1.1.0", &[], 7);
    let store = MemoryStore::new(Vec::new());
    store.keep(&copy_of(&new, PROGRAM)).unwrap();
    store.install(copy_of(&new, PROGRAM));
    for keeper in [Keeper::User, Keeper::Installer] {
        let kept = Kept {
            version: new.version.clone(),
            keeper,
        };
        store.break_copy(&kept, "it lacks its statement");
    }
    let opened = open(&store, &serving(Served::default(), &new), Some("1.1.0"));
    assert_eq!(started(&opened), ("1.1.0".to_owned(), Keeper::User));
    let removed = "Qordia 1.1.0 is removed, as it lacks its statement";
    assert_eq!(opened.warnings[0], removed);
    assert!(opened.warnings[1].contains("passed over: install it again"));
    assert_eq!(store.kept().unwrap().len(), 2, "the installer's is kept");
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_copy_signed_by_a_key_not_trusted_here_is_passed_over_and_kept() {
    // Such as one a later release's key signed, which a newer runtime fetched.
    let store = MemoryStore::new(Vec::new());
    store
        .keep(&copy_of(&built("1.1.0", &[], 3), PROGRAM))
        .unwrap();
    store
        .keep(&copy_of(&built("1.0.0", &[], 7), PROGRAM))
        .unwrap();
    let opened = open(&store, &Served::default(), None);
    assert_eq!(started(&opened).0, "1.0.0");
    let passed = "Qordia 1.1.0 is passed over, as its signature is by the key release-3, which is \
                  not trusted here";
    assert_eq!(opened.warnings, [passed]);
    assert_eq!(store.kept().unwrap().len(), 2);
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_version_an_installed_release_withdraws_is_not_chosen_though_it_never_ran() {
    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&built("1.2.0", &["1.0.0"], 7), PROGRAM));
    store
        .keep(&copy_of(&built("1.0.0", &[], 7), PROGRAM))
        .unwrap();
    let opened = open(&store, &Served::default(), Some("1.0.0"));
    assert_eq!(started(&opened), ("1.2.0".to_owned(), Keeper::Installer));
    assert!(
        opened.warnings[0].contains("withdrawn"),
        "{:?}",
        opened.warnings
    );
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_pin_policy_refuses_gives_the_newest_with_policys_reason() {
    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&built("1.0.0", &[], 7), PROGRAM));
    let (served, clock) = (Served::default(), FakeClock::new(Timestamp::EPOCH));
    let policies = machine_policy(json!({"AllowedRuntimeVersions": "<1.1"}));
    let rules = release_rules(&policies, UpdateMode::Self_);
    let pin = version("1.1.0");
    let open = |releases: &Releases<'_, _, _>| now(releases.open(Some(&pin), &rules));
    let opened = with_releases((&store, &served, &clock), open).unwrap();
    assert_eq!(started(&opened).0, "1.0.0");
    assert!(
        opened.warnings[0].contains("AllowedRuntimeVersions"),
        "{:?}",
        opened.warnings
    );
    assert_eq!(served.asked(), Vec::<String>::new());
}
