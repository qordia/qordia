//! Which versions of Qordia are fetched for the user, and from where.

use qordia_policy::{UpdateChannel, UpdateMode};
use serde_json::json;

use crate::support::{levels, machine};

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
