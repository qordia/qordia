//! Signed desks that open from the copy kept of their manifest while their server is down.

use core::time::Duration;
use std::fs;
use std::path::{Path, PathBuf};

use qordia_audit::fakes::recorded;
use qordia_core::Timestamp;
use qordia_manifest::Manifest;
use qordia_policy::Policies;
use qordia_policy::fakes::Signer;
use qordia_runtime::{FetchError, KeptManifests, ManifestSource, Oversight, load_manifest};
use qordia_types::audit_event_v1::AuditManifest;
use serde_json::{Value, json};

use crate::auditing::clock;
use crate::loading::machine_policy;
use crate::support::now;
use crate::trusting::{DESK, SIGNATURE, Served, desk_bytes, link};

const PLACE: &str = "https://desks.example/trading/";
const START: Timestamp = Timestamp::from_millis(1_780_000_000_000);
const HOUR: Duration = Duration::from_hours(1);

/// A manifest that opened, and when its server last gave it, if it is a copy, or why none did.
type Opened = Result<(Manifest, Option<Timestamp>), String>;

/// A computer that keeps copies in a folder, and IT's key.
struct Computer {
    root: tempfile::TempDir,
    it: Signer,
}

impl Computer {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
            it: Signer::new("it-2026", 7).unwrap(),
        }
    }

    /// Where it keeps copies, which is not there yet.
    fn folder(&self) -> PathBuf {
        self.root.path().join("manifests")
    }

    /// Policy that trusts only what IT signed.
    fn policies(&self) -> Policies {
        machine_policy(trusting(&self.it))
    }

    /// The same, and a desk opens without its server for `minutes`.
    fn limited(&self, minutes: u32) -> Policies {
        let mut policy = trusting(&self.it);
        policy["OfflineGraceMinutes"] = json!(minutes);
        machine_policy(policy)
    }

    /// Opens the desk at `source`, `after` the start, with what the auditor recorded of it.
    fn open(
        &self,
        source: &ManifestSource,
        policies: &Policies,
        served: &Served,
        after: Duration,
    ) -> (Opened, Option<AuditManifest>) {
        let (audit, sink) = recorded(clock());
        let oversight = Oversight {
            policies,
            audit: &audit,
        };
        let copies = KeptManifests {
            folder: Some(&self.folder()),
            now: START.saturating_add(after),
        };
        let opened = now(load_manifest(source, oversight, served, copies));
        let record = sink.records().remove(0).manifest;
        (opened.map_err(|error| error.to_string()), record)
    }

    /// When the server last gave the copy that opens `after` the start under `policies`, while the
    /// server answers `served`, or why none does.
    fn kept_at(
        &self,
        policies: &Policies,
        served: &Served,
        after: Duration,
    ) -> Result<Option<Timestamp>, String> {
        let (opened, _) = self.open(&link(DESK), policies, served, after);
        opened.map(|(_, kept_at)| kept_at)
    }

    /// The desk, as IT serves it signed.
    fn signed(&self) -> Served {
        let signature = self.it.sign(&desk_bytes(), PLACE);
        let served = Served::default().page(DESK, &desk_bytes());
        served.page(SIGNATURE, &signature)
    }

    /// Opens the desk while its server is up, which keeps its one copy, and returns its file.
    fn keep(&self) -> PathBuf {
        let opened = self.kept_at(&self.policies(), &self.signed(), Duration::ZERO);
        assert_eq!(opened, Ok(None));
        let [file] = &files(&self.folder())[..] else {
            panic!("one copy")
        };
        file.clone()
    }
}

fn trusting(signer: &Signer) -> Value {
    json!({"RequireSignedManifest": true, "ManifestSigningKeys": [signer.public_key()]})
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten();
    files.map(|file| file.unwrap().path()).collect()
}

/// The server answers `error` for the desk's manifest.
fn failing(error: FetchError) -> Served {
    Served::default().answer(DESK, Err(error))
}

fn down() -> Served {
    failing(FetchError::Failed("connection refused".to_owned()))
}

#[test]
fn a_signed_desk_opens_from_its_copy_while_its_server_is_down() {
    let computer = Computer::new();
    let policies = computer.policies();
    let first = computer.kept_at(&policies, &down(), Duration::ZERO);
    assert!(first.unwrap_err().contains("connection refused"));

    computer.keep();
    let unsigned = Served::default().page(DESK, &desk_bytes());
    for served in [
        down(),
        failing(FetchError::Timeout(Duration::from_secs(15))),
        failing(FetchError::Status(500)),
        failing(FetchError::Status(503)),
        unsigned.answer(SIGNATURE, Err(FetchError::Status(502))),
    ] {
        let opened = computer.kept_at(&policies, &served, HOUR * 1000);
        assert_eq!(opened, Ok(Some(START)));
    }
    let (opened, record) = computer.open(&link(DESK), &policies, &down(), HOUR);
    assert_eq!(opened.unwrap().0.platform().name, "Test Desk");
    let record = record.unwrap();
    assert_eq!(record.kept_at, Some(START.to_iso8601()));
    assert_eq!(record.signed_by.as_deref(), Some("it-2026"));

    let (_, record) = computer.open(&link(DESK), &policies, &computer.signed(), HOUR);
    assert_eq!(record.unwrap().kept_at, None);
    let opened = computer.kept_at(&policies, &down(), HOUR * 2);
    assert_eq!(opened, Ok(Some(START.saturating_add(HOUR))), "the last one");
}

#[test]
fn a_desk_that_opens_unsigned_is_not_kept() {
    let computer = Computer::new();
    let policies = machine_policy(json!({"AllowedManifestUrls": [PLACE]}));
    let opened = computer.kept_at(&policies, &computer.signed(), Duration::ZERO);
    assert_eq!(opened, Ok(None));
    assert_eq!(files(&computer.folder()).len(), 0);
}

#[test]
fn a_desk_its_server_no_longer_has_is_forgotten() {
    for status in [403, 404, 410] {
        let computer = Computer::new();
        let policies = computer.policies();
        let copy = computer.keep();
        let gone = failing(FetchError::Status(status));
        computer.kept_at(&policies, &gone, HOUR).unwrap_err();
        assert!(!copy.exists(), "{status}");
        computer.kept_at(&policies, &down(), HOUR).unwrap_err();
    }
}

#[test]
fn a_desk_whose_server_answers_does_not_open_from_its_copy() {
    let computer = Computer::new();
    let policies = computer.policies();
    let copy = computer.keep();
    for served in [
        failing(FetchError::Status(400)),
        failing(FetchError::TooLarge(9)),
        failing(FetchError::Redirect("http://desks.example/".to_owned())),
        Served::default().page(DESK, &desk_bytes()),
    ] {
        computer.kept_at(&policies, &served, HOUR).unwrap_err();
        assert!(copy.exists());
    }
}

#[test]
fn a_copy_opens_only_as_todays_policy_allows() {
    let computer = Computer::new();
    computer.keep();
    let opens = |policies: &Policies, after| computer.kept_at(policies, &down(), after).is_ok();
    let minute = Duration::from_mins(1);
    assert!(opens(&computer.limited(60), minute * 59));
    assert!(!opens(&computer.limited(60), minute * 60));
    assert!(!opens(&computer.limited(0), Duration::ZERO));

    let other = machine_policy(trusting(&Signer::new("it-2027", 8).unwrap()));
    assert!(!opens(&other, HOUR), "its key is replaced");
    // Nothing would check the signature.
    let anywhere = machine_policy(json!({"AllowedManifestUrls": [PLACE]}));
    assert!(!opens(&anywhere, HOUR));
}

#[test]
fn a_copy_of_a_day_to_come_opens_only_without_a_limit() {
    let computer = Computer::new();
    let policies = computer.policies();
    let online = computer.kept_at(&policies, &computer.signed(), HOUR);
    assert_eq!(online, Ok(None));
    // The clock was an hour ahead, and is right again.
    let limited = computer.limited(90);
    computer
        .kept_at(&limited, &down(), Duration::ZERO)
        .unwrap_err();
    let opened = computer.kept_at(&policies, &down(), Duration::ZERO);
    assert_eq!(opened, Ok(Some(START.saturating_add(HOUR))));
}

#[test]
fn no_copy_stays_that_is_older_than_the_desk_the_server_gave_since() {
    let computer = Computer::new();
    let signed = computer.policies();
    let copy = computer.keep();
    let anywhere = machine_policy(json!({"AllowedManifestUrls": [PLACE]}));
    let opened = computer.kept_at(&anywhere, &computer.signed(), HOUR);
    assert_eq!(opened, Ok(None));
    assert!(!copy.exists(), "the newer one was not checked");

    computer.keep();
    // Nothing can be written there.
    fs::create_dir(copy.with_extension("new")).unwrap();
    let opened = computer.kept_at(&signed, &computer.signed(), HOUR);
    assert_eq!(opened, Ok(None));
    assert!(!copy.exists(), "the newer one could not be kept");

    let never = computer.limited(0);
    fs::remove_dir(copy.with_extension("new")).unwrap();
    computer.keep();
    let opened = computer.kept_at(&never, &computer.signed(), HOUR);
    assert_eq!(opened, Ok(None));
    assert!(!copy.exists(), "it could never open");
}

#[test]
fn a_copy_that_was_changed_does_not_open() {
    let computer = Computer::new();
    let policies = computer.policies();
    let copy = computer.keep();
    let whole = fs::read_to_string(&copy).unwrap();
    for changed in [
        whole.replace("Test Desk", "Fake Desk"),
        whole.replace(DESK, "https://elsewhere.example/qordia.json"),
        whole[..whole.len() / 2].to_owned(),
    ] {
        assert_ne!(changed, whole);
        fs::write(&copy, changed).unwrap();
        computer.kept_at(&policies, &down(), HOUR).unwrap_err();
    }
}

#[test]
fn a_copy_is_the_desk_it_was_after_any_redirect_and_holds_no_token() {
    const SHORT: &str = "https://go.acme.example/desk";
    let computer = Computer::new();
    let policies = computer.policies();
    let signature = computer.it.sign(&desk_bytes(), PLACE);
    let (desk, signed) = (format!("{DESK}?token=x1"), format!("{SIGNATURE}?token=x1"));
    let served = Served::default().redirect(SHORT, &desk, &desk_bytes());
    let served = served.page(&signed, &signature);
    let open = |served, after| {
        let (opened, _) = computer.open(&link(SHORT), &policies, served, after);
        opened.unwrap().0
    };
    let online = open(&served, Duration::ZERO);
    let copy = fs::read_to_string(&files(&computer.folder())[0]).unwrap();
    assert!(copy.contains(DESK) && !copy.contains("x1"), "{copy}");
    let down = Served::default().answer(SHORT, Err(FetchError::Status(503)));
    let offline = open(&down, HOUR);
    assert_eq!(offline.location().as_str(), DESK);
    assert_eq!(offline.desk_id(), online.desk_id());
}

#[test]
fn only_so_many_copies_are_kept() {
    let computer = Computer::new();
    let policies = computer.policies();
    let signature = computer.it.sign(&desk_bytes(), PLACE);
    for day in 0..40 {
        let (desk, signed) = (
            format!("{DESK}?day={day}"),
            format!("{SIGNATURE}?day={day}"),
        );
        let served = Served::default().page(&desk, &desk_bytes());
        let served = served.page(&signed, &signature);
        let (opened, _) = computer.open(&link(&desk), &policies, &served, HOUR);
        opened.unwrap();
    }
    assert_eq!(files(&computer.folder()).len(), 32);
}
