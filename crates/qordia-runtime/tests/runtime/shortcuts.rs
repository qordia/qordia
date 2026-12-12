//! A user's own keys for commands: theirs before the team's, the desk's and the commands' own, on
//! every computer they use, unless policy locks the command.

use std::sync::Arc;

use qordia_core::Timestamp;
use qordia_manifest::TeamDefaults;
use qordia_modules::{Lock, Locks};
use qordia_permissions::Command;
use qordia_workspace::{Documents, SettingKey, UserKey};
use serde_json::json;

use crate::choosing::{by_app, heard_by, registry_of, start, window};
use crate::commands::{audit, handle, told};
use crate::hotkeys::{hotkey, launcher};
use crate::loading::fixture_manifest;
use crate::roaming::with;
use crate::signing::{open_asked, sign_in, sign_out, signed_in_on};
use crate::support::{Desk, ISSUER, desk_with, manifest_with_sign_in};
use crate::sync::{Service, computer_with, sync};

/// `user` gives `command` the key `raw`, in the store of `desk`.
fn give(desk: &Desk, user: UserKey, command: &str, raw: &str) {
    let documents = Documents {
        store: desk.store.clone(),
        by: "test".into(),
        edited: None,
    };
    let id = desk.runtime.manifest().platform().id.clone();
    let at = SettingKey::shortcut(id, user, command).unwrap();
    let kept = documents.set_setting(&at, Some(json!(raw)), Timestamp::EPOCH);
    kept.unwrap();
}

/// The desk of the fixture with sign-in, `acme.launcher` and `acme.audit`, whose team gives the
/// keys `team`, and which policy locks the commands of `locked`.
fn desk(team: &[(&str, &str)], locked: &[&str]) -> Desk {
    let manifest = manifest_with_sign_in();
    let mut modules = registry_of(&manifest, &[launcher(), audit()]);
    let hotkeys = team
        .iter()
        .map(|(command, raw)| ((*command).to_owned(), hotkey(raw)));
    let team = TeamDefaults {
        hotkeys: hotkeys.collect(),
        ..TeamDefaults::default()
    };
    assert_eq!(modules.set_team(&team), []);
    let locks = locked.iter().map(|raw| Lock::parse(raw).unwrap());
    modules.set_locks(Locks::new(locks.collect()));
    desk_with(manifest, modules, Arc::default(), None)
}

fn alice() -> UserKey {
    UserKey::of(ISSUER, "alice")
}

fn last_keys(desk: &Desk) -> Vec<String> {
    desk.hotkeys.take().pop().unwrap_or_default()
}

#[test]
fn a_users_keys_go_before_the_desks_from_sign_in_until_they_sign_out() {
    let desk = desk(&[], &[]);
    give(&desk, alice(), "acme.launcher.show", "Alt+L");
    // The launcher's own key, which she moved.
    give(&desk, alice(), "acme.audit.show", "CmdOrCtrl+Space");
    let opened = by_app(signed_in_on(&desk));
    assert_eq!(last_keys(&desk), ["Alt+L", "CmdOrCtrl+Space"]);
    let page = window(&opened, "acme.launcher");
    handle(&desk, &page, "acme.launcher.show", true).ok();
    desk.runtime.press(&hotkey("Alt+L"));
    assert_eq!(heard_by(&desk, &page), [told("acme.launcher.show")]);
    // As the system may name the key it was asked for.
    desk.runtime.press(&hotkey("Ctrl+Space"));
    assert_eq!(desk.notifier.take()[0].0, "Show audit log");
    let listed = desk
        .call_module(&page, Command::ListCommands, &json!({}))
        .ok();
    assert_eq!(listed[0]["hotkey"], "Alt+L");

    sign_out(&desk);
    let none: [&str; 0] = [];
    assert_eq!(
        desk.hotkeys.take(),
        [none],
        "the keyboard goes, and no other keys before it"
    );
    desk.user.set("bob");
    sign_in(&desk);
    open_asked(&desk);
    assert_eq!(
        last_keys(&desk),
        ["Ctrl+Space", "Ctrl+Shift+A"],
        "bob has none of his own"
    );
}

#[test]
fn policy_locks_a_commands_key_and_a_key_that_cannot_be_read_gives_way_to_the_teams() {
    let desk = desk(
        &[
            ("acme.launcher.show", "Alt+T"),
            ("acme.audit.show", "Alt+A"),
        ],
        &["acme.launcher.show"],
    );
    give(&desk, alice(), "acme.launcher.show", "Alt+L");
    give(&desk, alice(), "acme.audit.show", "not a key");
    signed_in_on(&desk);
    assert_eq!(last_keys(&desk), ["Alt+T", "Alt+A"]);
}

#[test]
fn keys_the_user_gives_on_another_computer_apply_at_once() {
    let service = Service::default();
    let (home, _) = with(&service, launcher());
    let office = computer_with(&service, &[launcher(), audit()]);
    sync(&office).unwrap();
    let opened = by_app(open_asked(&office));
    assert_eq!(last_keys(&office), ["Ctrl+Space", "Ctrl+Shift+A"]);
    give(&home, alice(), "acme.launcher.show", "Alt+L");
    give(&home, alice(), "acme.audit.show", "Alt+A");
    sync(&home).unwrap();
    sync(&office).unwrap();
    assert_eq!(
        office.hotkeys.take(),
        [["Alt+L", "Alt+A"]],
        "the system hears of them at once, as the desk has the keyboard"
    );
    let page = window(&opened, "acme.launcher");
    let listed = office
        .call_module(&page, Command::ListCommands, &json!({}))
        .ok();
    assert_eq!(listed[0]["hotkey"], "Alt+L");
}

#[test]
fn on_a_desk_nobody_signs_in_to_the_keys_are_everyones_from_the_start() {
    let manifest = fixture_manifest();
    let modules = registry_of(&manifest, &[launcher()]);
    let desk = desk_with(manifest, modules, Arc::default(), None);
    give(&desk, UserKey::anyone(), "acme.launcher.show", "Alt+L");
    let (desk, _) = start(desk);
    assert_eq!(last_keys(&desk), ["Alt+L"]);
}
