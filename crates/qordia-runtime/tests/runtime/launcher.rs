//! Opening a desk from the launcher: the runtime that starts, one that crashes as it starts, the
//! cleanup after, and the version a desk pins as the launcher learns it.

use core::cell::RefCell;
use core::time::Duration;
use std::fs;

use qordia_audit::Exit;
use qordia_core::Timestamp;
use qordia_core::fakes::FakeClock;
use qordia_releases::fakes::MemoryStore;
use qordia_releases::{Fact, RuntimeStore};
use qordia_runtime::{
    Installed, KeptManifests, Launched, ManifestSource, Outcome, Releases, Runs, Start, desk_pin,
    release_rules,
};
use qordia_types::policy_v1::{UpdateChannel, UpdateMode};
use semver::Version;
use serde_json::{Value, json};

use crate::loading::{machine_policy, unmanaged};
use crate::releases::{PROGRAM, built, copy_of, version, with_releases};
use crate::support::now;
use crate::trusting::{DESK, SIGNATURE, Served, desk_bytes, link, url};

/// What `ACCESS_VIOLATION` ends a program with on Windows.
const CRASH: Exit = Exit::Code(0xC000_0005);

/// How a runtime of a version goes once started.
#[derive(Clone, Copy)]
enum Goes {
    /// It crashes before its desk is up.
    Crashes,
    /// Its desk is up.
    Up,
    /// It ends with this exit code, as when it hands over or reports an error.
    Ends(u32),
    /// It runs, and its desk is never up.
    Starts,
    /// It cannot start.
    Fails,
}

/// Programs that go as `goes` says, by version, and record when a desk is up in `store`.
struct Programs<'a> {
    store: &'a MemoryStore,
    goes: Vec<(&'static str, Goes)>,
    started: RefCell<Vec<(String, Vec<String>)>>,
    running: Option<Vec<Version>>,
}

impl<'a> Programs<'a> {
    fn new(store: &'a MemoryStore, goes: &[(&'static str, Goes)]) -> Self {
        Self {
            store,
            goes: goes.to_vec(),
            started: RefCell::default(),
            running: Some(Vec::new()),
        }
    }

    fn goes(&self, version: &Version) -> Goes {
        let found = self
            .goes
            .iter()
            .find(|(raw, _)| *raw == version.to_string());
        found.map_or(Goes::Starts, |(_, goes)| *goes)
    }

    /// The versions started, in order.
    fn started(&self) -> Vec<String> {
        self.started
            .borrow()
            .iter()
            .map(|(v, _)| v.clone())
            .collect()
    }
}

impl Runs for Programs<'_> {
    type Started = Version;

    fn start(&self, start: &Start, args: &[String]) -> Result<Version, String> {
        let version = start.kept.version.clone();
        if matches!(self.goes(&version), Goes::Fails) {
            return Err("access is denied".to_owned());
        }
        let started = (version.to_string(), args.to_vec());
        self.started.borrow_mut().push(started);
        Ok(version)
    }

    fn ended(&self, started: &mut Version, _: Duration) -> Option<Exit> {
        match self.goes(started) {
            Goes::Crashes => Some(CRASH),
            Goes::Ends(code) => Some(Exit::Code(code)),
            Goes::Up => {
                let up = Fact::Up(started.clone());
                self.store.record(&up, Timestamp::EPOCH).unwrap();
                None
            }
            Goes::Starts | Goes::Fails => None,
        }
    }

    fn running(&self) -> Option<Vec<Version>> {
        self.running.clone()
    }
}

/// A store that keeps the releases of `raw`, each signed by the trusted key.
fn keeping(raw: &[&str]) -> MemoryStore {
    let store = MemoryStore::new(Vec::new());
    for raw in raw {
        store.keep(&copy_of(&built(raw, &[], 7), PROGRAM)).unwrap();
    }
    store
}

/// What opening a desk without a pin from the launcher gives, starting `programs`.
fn launch(store: &MemoryStore, programs: &Programs<'_>) -> Launched {
    let policies = unmanaged();
    let rules = release_rules(&policies, UpdateMode::Managed);
    let clock = FakeClock::new(Timestamp::EPOCH);
    let args = ["--manifest".to_owned(), DESK.to_owned()];
    let launch = |releases: &Releases<'_, MemoryStore, Served>| {
        now(releases.launch((None, &args, Installed::User), &rules, programs))
    };
    with_releases((store, &Served::default(), &clock), launch).unwrap()
}

fn bad(store: &MemoryStore) -> Vec<String> {
    let facts = store.facts(UpdateChannel::Stable).unwrap();
    facts.bad.iter().map(ToString::to_string).collect()
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_runtime_that_crashes_as_it_starts_is_passed_over_and_the_one_before_starts() {
    let store = keeping(&["1.0.0", "1.1.0"]);
    let programs = Programs::new(&store, &[("1.1.0", Goes::Crashes), ("1.0.0", Goes::Up)]);
    let launched = launch(&store, &programs);
    assert_eq!(launched.outcome, Outcome::Runs(version("1.0.0")));
    let crashed = "Qordia 1.1.0 crashed as it started, so it is passed over from now on";
    assert_eq!(launched.warnings, [crashed]);
    assert_eq!(programs.started(), ["1.1.0", "1.0.0"]);
    let args = &programs.started.borrow()[0].1;
    assert_eq!(args, &["--manifest", DESK, "--from-launcher=user"]);
    assert_eq!(bad(&store), ["1.1.0"]);
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_crash_marks_nothing_when_the_version_ran_here_or_no_other_may() {
    let ran_here = keeping(&["1.0.0", "1.1.0"]);
    ran_here
        .record(&Fact::Up(version("1.1.0")), Timestamp::EPOCH)
        .unwrap();
    for store in [ran_here, keeping(&["1.1.0"])] {
        let programs = Programs::new(&store, &[("1.1.0", Goes::Crashes)]);
        let launched = launch(&store, &programs);
        assert_eq!(launched.outcome, Outcome::Ended(version("1.1.0"), CRASH));
        assert_eq!(bad(&store), Vec::<String>::new());
    }
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_runtime_that_ends_or_never_comes_up_is_left_as_it_is() {
    // It handed over to the desk that runs, or told the user why the desk did not open.
    for code in [0, 1] {
        let store = keeping(&["1.0.0", "1.1.0"]);
        let programs = Programs::new(&store, &[("1.1.0", Goes::Ends(code))]);
        let launched = launch(&store, &programs);
        let ended = Outcome::Ended(version("1.1.0"), Exit::Code(code));
        assert_eq!(launched.outcome, ended);
        assert_eq!(programs.started(), ["1.1.0"]);
    }
    // Its user has not yet signed in when the launcher stops waiting.
    let store = keeping(&["1.1.0"]);
    let programs = Programs::new(&store, &[("1.1.0", Goes::Starts)]);
    assert_eq!(
        launch(&store, &programs).outcome,
        Outcome::Runs(version("1.1.0"))
    );
}

#[test]
fn without_a_runtime_that_may_start_none_does() {
    let store = keeping(&[]);
    let programs = Programs::new(&store, &[]);
    let launched = launch(&store, &programs);
    let why = "no version of Qordia that policy allows is installed".to_owned();
    assert_eq!(launched.outcome, Outcome::Nothing(why));
    assert_eq!(programs.started(), Vec::<String>::new());
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_runtime_that_cannot_start_says_why() {
    let store = keeping(&["1.1.0"]);
    let programs = Programs::new(&store, &[("1.1.0", Goes::Fails)]);
    let launched = launch(&store, &programs);
    let why = "Qordia 1.1.0 could not start: access is denied".to_owned();
    assert_eq!(launched.outcome, Outcome::Nothing(why));
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn the_cleanup_follows_unless_the_programs_that_run_cannot_be_read() {
    // The user's 1.0.0 is spare, as an installer keeps it too.
    let store = keeping(&["1.0.0", "1.1.0"]);
    store.install(copy_of(&built("1.0.0", &[], 7), PROGRAM));
    let mut programs = Programs::new(&store, &[("1.1.0", Goes::Up)]);
    programs.running = None;
    launch(&store, &programs);
    assert_eq!(store.kept().unwrap().len(), 3);
    programs.running = Some(vec![version("1.1.0")]);
    launch(&store, &programs);
    assert_eq!(store.kept().unwrap().len(), 2);
}

/// The desk, made for the runtime 1.1.0.
fn pinned_desk() -> Vec<u8> {
    let mut desk: Value = serde_json::from_slice(&desk_bytes()).unwrap();
    desk["runtime"] = json!({ "version": "1.1.0" });
    serde_json::to_vec(&desk).unwrap()
}

#[test]
fn a_desk_pin_is_read_from_its_file_or_fetched_unless_a_link_names_the_desk() {
    let policies = unmanaged();
    let none = KeptManifests {
        folder: None,
        now: Timestamp::EPOCH,
    };
    let pin =
        |source: &ManifestSource, served: &Served| now(desk_pin(source, &policies, served, none));
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("qordia.json");
    fs::write(&file, pinned_desk()).unwrap();
    let pinned = Some(version("1.1.0"));
    assert_eq!(pin(&ManifestSource::File(file), &Served::default()), pinned);
    let served = Served::default().page(DESK, &pinned_desk());
    assert_eq!(pin(&url(DESK), &served), pinned);
    assert_eq!(pin(&link(DESK), &served), None);
    assert_eq!(served.asked(), [DESK], "a link's desk is not fetched");
    let unpinned = Served::default().page(DESK, &desk_bytes());
    assert_eq!(pin(&url(DESK), &unpinned), None);
}

#[test]
#[cfg_attr(miri, ignore = "elliptic-curve arithmetic is too slow under miri")]
fn a_link_desk_pin_is_read_from_the_copy_kept_of_it() {
    let it = qordia_policy::fakes::Signer::new("it-2026", 7).unwrap();
    let policy = json!({"RequireSignedManifest": true, "ManifestSigningKeys": [it.public_key()]});
    let policies = machine_policy(policy);
    let signature = it.sign(&pinned_desk(), "https://desks.example/trading/");
    let served = Served::default().page(DESK, &pinned_desk());
    let served = served.page(SIGNATURE, &signature);
    let folder = tempfile::tempdir().unwrap();
    let copies = KeptManifests {
        folder: Some(folder.path()),
        now: Timestamp::EPOCH,
    };
    let oversight = crate::loading::overseen(&policies);
    now(qordia_runtime::load_manifest(
        &link(DESK),
        oversight,
        &served,
        copies,
    ))
    .unwrap();
    let pin = now(desk_pin(&link(DESK), &policies, &Served::default(), copies));
    assert_eq!(pin, Some(version("1.1.0")));
}
