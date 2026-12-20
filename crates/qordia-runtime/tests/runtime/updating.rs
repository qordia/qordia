//! Updates of the runtimes a computer keeps: the check on a channel, a crash, a rollback and the
//! cleanup.

use qordia_core::fakes::FakeClock;
use qordia_core::{ErrorCode, Timestamp};
use qordia_policy::Policies;
use qordia_releases::fakes::MemoryStore;
use qordia_releases::{Fact, Keeper, RuntimeStore};
use qordia_runtime::{Releases, Update, release_rules};
use qordia_types::policy_v1::UpdateMode;
use serde_json::json;

use crate::loading::{machine_policy, unmanaged};
use crate::releases::{
    CHANNELS, HOUR, PROGRAM, built, copy_of, open, serving, started, version, with_releases,
};
use crate::support::now;
use crate::trusting::Served;

/// What a check for an update at `at` gives, with `UpdateMode` `mode`.
fn update(store: &MemoryStore, served: &Served, mode: UpdateMode, at: u64) -> Update {
    update_under(&unmanaged(), store, served, mode, at)
}

/// What a check for an update does at `at`, as [`update`] says, under `policies`.
fn update_under(
    policies: &Policies,
    store: &MemoryStore,
    served: &Served,
    mode: UpdateMode,
    at: u64,
) -> Update {
    let rules = release_rules(policies, mode);
    let clock = FakeClock::new(Timestamp::from_millis(at));
    let check = |releases: &Releases<'_, _, _>| now(releases.check_for_update(&rules));
    with_releases((store, served, &clock), check).unwrap()
}

/// The file of the stable channel that offers `version`.
fn offer(version: &str) -> String {
    json!({"channel": "stable", "version": version}).to_string()
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn an_update_is_fetched_when_due_and_newer() {
    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&built("1.0.0", &[], 7), PROGRAM));
    let channel = format!("{CHANNELS}stable.json");
    let served = serving(Served::default(), &built("1.1.0", &[], 7));
    let served = served.page(&channel, offer("1.1.0").as_bytes());
    let due = |mode, at| update(&store, &served, mode, at);
    assert!(matches!(due(UpdateMode::Managed, HOUR), Update::Never));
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
fn an_update_that_cannot_be_fetched_or_read_is_unread_and_one_refused_is_rejected() {
    let store = MemoryStore::new(Vec::new());
    let channel = format!("{CHANNELS}stable.json");
    let served = Served::default().page(&channel, offer("1.2.0").as_bytes());
    let unfetched = update(&store, &served, UpdateMode::Self_, 16 * HOUR);
    let Update::Unreadable(why) = unfetched else {
        panic!("{unfetched:?}");
    };
    assert_eq!(qordia_core::Classify::code(&why), ErrorCode::NotFound);

    let served = serving(Served::default(), &built("1.2.0", &[], 3));
    let served = served.page(&channel, offer("1.2.0").as_bytes());
    let rejected = update(&store, &served, UpdateMode::Self_, 24 * HOUR);
    let Update::Rejected { version: to, why } = rejected else {
        panic!("{rejected:?}");
    };
    assert_eq!(to, version("1.2.0"));
    assert!(why.to_string().contains("not trusted here"), "{why}");

    let beta = json!({"channel": "beta", "version": "9.0.0"}).to_string();
    let served = Served::default().page(&channel, beta.as_bytes());
    let unreadable = update(&store, &served, UpdateMode::Self_, 32 * HOUR);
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
    let offer = offer("1.3.0");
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

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn the_broad_ring_takes_what_its_own_file_of_the_channel_offers() {
    let store = MemoryStore::new(Vec::new());
    store.install(copy_of(&built("1.0.0", &[], 7), PROGRAM));
    let (pilot, broad) = (
        format!("{CHANNELS}stable.json"),
        format!("{CHANNELS}stable-broad.json"),
    );
    let served = serving(Served::default(), &built("1.1.0", &[], 7))
        .page(&pilot, offer("1.2.0").as_bytes())
        .page(&broad, offer("1.1.0").as_bytes());
    let policies = machine_policy(json!({"UpdateRing": "broad"}));
    let applied = update_under(&policies, &store, &served, UpdateMode::Self_, HOUR);
    assert!(
        matches!(&applied, Update::Applied(to) if *to == version("1.1.0")),
        "{applied:?}"
    );
    assert!(!served.asked().contains(&pilot), "{:?}", served.asked());
}
