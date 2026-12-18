//! The runtimes a computer keeps: which opens a desk, fetched and checked first, the update check,
//! a crash, a rollback and the cleanup.

use qordia_core::fakes::FakeClock;
use qordia_core::{Timestamp, hex};
use qordia_modules::fakes::packed;
use qordia_policy::fakes::Signer;
use qordia_releases::fakes::MemoryStore;
use qordia_releases::{Fact, Keeper, Kept, Release, ReleaseFile, RuntimeStore};
use qordia_runtime::{Opened, Releases, Runtimes, Update, release_rules};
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
const CHANNELS: &str = "https://qordia.example/releases/";
const PROGRAM: &[u8] = b"MZ the runtime";
const HOUR: u64 = 60 * 60 * 1000;

fn version(raw: &str) -> Version {
    Version::parse(raw).unwrap()
}

/// A release's statement, its signature and its package's `.tgz`.
struct Built {
    version: Version,
    statement: Vec<u8>,
    signature: Vec<u8>,
    tarball: Vec<u8>,
}

/// The release of `raw`, withdrawing `withdrawn`, signed by the key of `seed`: [`keys`] trusts
/// only 7's.
fn built(raw: &str, withdrawn: &[&str], seed: u8) -> Built {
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
fn copy_of(built: &Built, program: &[u8]) -> Release {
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
fn serving(served: Served, built: &Built) -> Served {
    let at = format!("{RELEASES}v{}/", built.version);
    let name = format!("{at}qordia-runtime-{}.json", built.version);
    let tarball = format!("{at}qordia-runtime-{PLATFORM}-{}.tgz", built.version);
    let served = served.page(&format!("{name}.jws"), &built.signature);
    served
        .page(&name, &built.statement)
        .page(&tarball, &built.tarball)
}

/// What `run` gives with the runtimes `store` keeps, `served` serves, and `clock`'s time.
fn with_releases<R>(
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
fn open(store: &MemoryStore, served: &Served, pin: Option<&str>) -> Opened {
    let policies = unmanaged();
    let rules = release_rules(&policies, UpdateMode::Managed);
    let (pin, clock) = (pin.map(version), FakeClock::new(Timestamp::EPOCH));
    let open = |releases: &Releases<'_, _, _>| now(releases.open(pin.as_ref(), &rules));
    with_releases((store, served, &clock), open).unwrap()
}

fn started(opened: &Opened) -> (String, Keeper) {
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

/// What a check for an update at `at` gives, with `UpdateMode` `mode`.
fn update(store: &MemoryStore, served: &Served, mode: UpdateMode, at: u64) -> Update {
    let policies = unmanaged();
    let rules = release_rules(&policies, mode);
    let clock = FakeClock::new(Timestamp::from_millis(at));
    let check = |releases: &Releases<'_, _, _>| now(releases.check_for_update(&rules));
    with_releases((store, served, &clock), check).unwrap()
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn an_update_is_fetched_when_due_and_newer() {
    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&built("1.0.0", &[], 7), PROGRAM));
    let offer = |raw: &str| json!({"channel": "stable", "version": raw}).to_string();
    let channel = format!("{CHANNELS}stable.json");
    let served = serving(Served::default(), &built("1.1.0", &[], 7));
    let served = served.page(&channel, offer("1.1.0").as_bytes());
    let due = |mode, at| update(&store, &served, mode, at);
    assert!(matches!(due(UpdateMode::Managed, HOUR), Update::NotDue));
    assert_eq!(served.asked(), Vec::<String>::new());
    let applied = due(UpdateMode::Self_, HOUR);
    assert!(
        matches!(&applied, Update::Applied(to) if *to == version("1.1.0")),
        "{applied:?}"
    );
    assert!(matches!(due(UpdateMode::Self_, 2 * HOUR), Update::NotDue));
    assert!(matches!(due(UpdateMode::Self_, 8 * HOUR), Update::Current));

    // The installer's version counts as verified, so it is not fetched again.
    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&built("1.1.0", &[], 7), PROGRAM));
    assert!(matches!(
        update(&store, &served, UpdateMode::Self_, HOUR),
        Update::Current
    ));
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn an_update_that_cannot_be_fetched_or_read_is_reported_with_its_code() {
    let store = MemoryStore::new(Vec::new());
    let offer = |raw: &str| json!({"channel": "stable", "version": raw}).to_string();
    let channel = format!("{CHANNELS}stable.json");
    let served = Served::default().page(&channel, offer("1.2.0").as_bytes());
    let rejected = update(&store, &served, UpdateMode::Self_, 16 * HOUR);
    let Update::Rejected { version: to, why } = rejected else {
        panic!("{rejected:?}");
    };
    assert_eq!(to, version("1.2.0"));
    assert_eq!(
        qordia_core::Classify::code(&why),
        qordia_core::ErrorCode::NotFound
    );

    let beta = json!({"channel": "beta", "version": "9.0.0"}).to_string();
    let served = Served::default().page(&channel, beta.as_bytes());
    let unreadable = update(&store, &served, UpdateMode::Self_, 24 * HOUR);
    let Update::Unreadable(why) = unreadable else {
        panic!("{unreadable:?}");
    };
    assert_eq!(why.to_string(), "stable.json is the file of beta");
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_crash_a_rollback_and_the_cleanup_mark_and_remove_versions() {
    let store = MemoryStore::new(Vec::new());
    for raw in ["1.0.0", "1.1.0"] {
        store.keep(&copy_of(&built(raw, &[], 7), PROGRAM)).unwrap();
    }
    store.install(copy_of(&built("0.9.0", &[], 7), b"MZ changed"));
    let policies = unmanaged();
    let rules = release_rules(&policies, UpdateMode::Self_);
    let clock = FakeClock::new(Timestamp::EPOCH);
    store
        .record(&Fact::Up(version("1.0.0")), Timestamp::EPOCH)
        .unwrap();
    with_releases((&store, &Served::default(), &clock), |releases| {
        let runtimes = &releases.runtimes;
        assert!(runtimes.crashed(&version("1.1.0"), &rules).unwrap());
        assert!(!runtimes.crashed(&version("1.0.0"), &rules).unwrap());
        // 0.9.0 does not pass its check, so nothing is left to roll back to.
        assert_eq!(runtimes.roll_back(&rules).unwrap(), None);
        clock.set(Timestamp::from_millis(31 * 24 * HOUR));
        let removed = runtimes.clean_up(&rules, &[]).unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].0, version("1.1.0"));
    });
    assert_eq!(store.kept().unwrap().len(), 2);
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_damaged_copy_is_removed_before_its_version_is_fetched_as_an_update() {
    let store = MemoryStore::new(Vec::new());
    let new = built("1.3.0", &[], 7);
    store.keep(&copy_of(&new, b"MZ changed")).unwrap();
    let channel = format!("{CHANNELS}stable.json");
    let offer = json!({"channel": "stable", "version": "1.3.0"}).to_string();
    let served = serving(Served::default(), &new).page(&channel, offer.as_bytes());
    let applied = update(&store, &served, UpdateMode::Self_, HOUR);
    assert!(
        matches!(&applied, Update::Applied(to) if *to == new.version),
        "{applied:?}"
    );
    let opened = open(&store, &Served::default(), Some("1.3.0"));
    assert_eq!(started(&opened), ("1.3.0".to_owned(), Keeper::User));
    assert_eq!(opened.warnings, Vec::<String>::new());
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn the_cleanup_trusts_an_installers_copy_only_if_it_passes_its_check() {
    let store = MemoryStore::new(Vec::new());
    let (good, damaged) = (built("1.0.0", &[], 7), built("0.9.0", &[], 7));
    store.install(copy_of(&good, PROGRAM));
    store.install(copy_of(&damaged, b"MZ changed"));
    for built in [&good, &damaged] {
        store.keep(&copy_of(built, PROGRAM)).unwrap();
        let verified = Fact::Verified(built.version.clone());
        store.record(&verified, Timestamp::EPOCH).unwrap();
    }
    let policies = unmanaged();
    let rules = release_rules(&policies, UpdateMode::Self_);
    let clock = FakeClock::new(Timestamp::EPOCH);
    let clean = |releases: &Releases<'_, _, _>| releases.runtimes.clean_up(&rules, &[]);
    let removed = with_releases((&store, &Served::default(), &clock), clean).unwrap();
    let removed: Vec<_> = removed
        .into_iter()
        .map(|(version, done)| (version, done.is_ok()))
        .collect();
    assert_eq!(removed, [(good.version, true)]);
    assert_eq!(store.kept().unwrap().len(), 3);
}
