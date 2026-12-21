//! Which versions of Qordia are fetched for the user, and from where.

use qordia_policy::{UpdateChannel, UpdateMode, UpdateRing};
use serde_json::json;

use crate::support::{levels, machine, url};

#[test]
fn modes_and_channels_rank_from_the_narrowest() {
    use UpdateMode::{Managed, Off, Self_};
    assert!(Off < Managed && Managed < Self_);
    assert!(UpdateChannel::Stable < UpdateChannel::Beta);
}

#[test]
fn unset_is_the_launchers_mode_and_stable() {
    let none = levels(None, None);
    assert_eq!(none.update_mode(UpdateMode::Self_), UpdateMode::Self_);
    assert_eq!(none.update_mode(UpdateMode::Managed), UpdateMode::Managed);
    assert_eq!(none.update_channel(), UpdateChannel::Stable);
    let user = levels(None, Some(json!({"UpdateMode": "self"})));
    assert_eq!(user.update_mode(UpdateMode::Managed), UpdateMode::Self_);
}

#[test]
fn the_narrowest_any_level_sets_wins() {
    let computer = json!({"UpdateMode": "managed", "UpdateChannel": "beta"});
    let user = json!({"UpdateMode": "self", "UpdateChannel": "stable"});
    let both = levels(Some(computer.clone()), Some(user));
    assert_eq!(both.update_mode(UpdateMode::Self_), UpdateMode::Managed);
    assert_eq!(both.update_channel(), UpdateChannel::Stable);
    let beta = json!({"UpdateChannel": "beta"});
    let both_beta = levels(Some(computer), Some(beta.clone()));
    assert_eq!(both_beta.update_channel(), UpdateChannel::Beta);
    assert_eq!(
        levels(None, Some(beta)).update_channel(),
        UpdateChannel::Beta
    );
    let off = levels(None, Some(json!({"UpdateMode": "off"})));
    assert_eq!(off.update_mode(UpdateMode::Self_), UpdateMode::Off);
}

#[test]
fn a_value_that_cannot_be_read_counts_as_the_narrowest() {
    let read = machine(json!({"UpdateMode": "always", "UpdateChannel": 2}));
    assert_eq!(read.update_mode(UpdateMode::Self_), UpdateMode::Off);
    assert_eq!(read.update_channel(), UpdateChannel::Stable);
    assert_eq!(read.issues().len(), 2);
}

#[test]
fn rings_rank_broad_first_and_broad_wins() {
    assert!(UpdateRing::Broad < UpdateRing::Pilot);
    assert_eq!(levels(None, None).update_ring(), UpdateRing::Pilot);
    let broad = json!({"UpdateRing": "broad"});
    let pilot = json!({"UpdateRing": "pilot"});
    let both = levels(Some(pilot.clone()), Some(broad.clone()));
    assert_eq!(both.update_ring(), UpdateRing::Broad);
    assert_eq!(
        levels(Some(broad), Some(pilot)).update_ring(),
        UpdateRing::Broad
    );
    let unreadable = machine(json!({"UpdateRing": "first"}));
    assert_eq!(unreadable.update_ring(), UpdateRing::Broad);
    assert_eq!(unreadable.issues().len(), 1);
}

#[test]
fn the_mirror_is_a_folder_the_computers_policy_names() {
    assert_eq!(levels(None, None).update_mirror(), None);
    let set = machine(json!({"UpdateMirrorUrl": "https://mirror.acme.example/qordia"}));
    let folder = url("https://mirror.acme.example/qordia");
    assert_eq!(set.update_mirror(), Some(&folder));
    let files = machine(json!({"UpdateMirrorUrl": "file:///C:/Mirror/"}));
    assert_eq!(files.update_mirror(), Some(&url("file:///C:/Mirror/")));
    let user = levels(
        None,
        Some(json!({"UpdateMirrorUrl": "https://elsewhere.example/"})),
    );
    assert_eq!(user.update_mirror(), None);
    assert_eq!(user.update_mode(UpdateMode::Self_), UpdateMode::Self_);
    assert_eq!(user.issues().len(), 1, "a user may not set it");
}

#[test]
fn a_mirror_that_cannot_be_read_fetches_nothing() {
    for raw in [json!("http://mirror.acme.example/"), json!(3)] {
        let read = machine(json!({"UpdateMirrorUrl": raw, "UpdateMode": "self"}));
        assert_eq!(read.update_mirror(), None);
        assert_eq!(read.update_mode(UpdateMode::Self_), UpdateMode::Off);
        assert_eq!(read.issues().len(), 1);
    }
}
