//! App windows show which user channel they are on, by their icons, titles and borders as the user has
//! it, and their users change it in the windows' system menus.

use core::time::Duration;
use std::sync::Arc;

use qordia_core::{InstanceId, Srgb8};
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::{ChannelIcon, ChannelMenu, HostEvent, MenuPick, TabLook, WindowLook};
use serde_json::{Value, json};

use crate::agent_tools::call;
use crate::approvals::{answer, desk as desk_with_agents};
use crate::calls::{ladder, launch_ladder};
use crate::channels::{join, picker};
use crate::choosing::{registry_of, signed_in_with, start, started, window};
use crate::desk_settings::{set_any, settings_page};
use crate::layouts::CHANNEL as ONE;
use crate::marking::goes_to;
use crate::support::{Desk, desk_for, desk_with, fixture_with};
use crate::texts::in_french;

const TWO: &str = "fdc3.channel.2";
const RED: Srgb8 = Srgb8 {
    red: 255,
    green: 0,
    blue: 0,
};

/// How the window of `instance` was asked to look, in order, since the last look.
pub(crate) fn looks_of(desk: &Desk, instance: &InstanceId) -> Vec<WindowLook> {
    let asked = desk.host.looks().into_iter();
    let its = asked.filter(|(dressed, _)| dressed == instance);
    its.map(|(_, look)| look).collect()
}

/// How the window of `instance` was last asked to look, since the last look.
pub(crate) fn look(desk: &Desk, instance: &InstanceId) -> Option<WindowLook> {
    looks_of(desk, instance).pop()
}

/// The number in the icon that the window of `instance` was last asked to have, since the last look.
fn number(desk: &Desk, instance: &InstanceId) -> Option<char> {
    look(desk, instance).unwrap().icon.map(|icon| icon.glyph)
}

/// The manifest of the fixture, whose windows show their channels as `channels` has it.
fn showing(channels: &Value) -> Manifest {
    fixture_with(|manifest| manifest["theme"]["channels"] = channels.clone())
}

/// The user picks `channel` in the system menu of the window of `instance`.
pub(crate) fn pick(desk: &Desk, instance: &InstanceId, channel: Option<&str>) {
    let picked = HostEvent::Picked {
        instance: instance.clone(),
        what: MenuPick::Channel(channel.map(str::to_owned)),
    };
    desk.runtime.on_host_event(&picked).unwrap();
}

#[test]
fn a_window_says_its_channel_and_its_user_changes_it() {
    let (desk, opened) = started(&[picker("acme.picker", &["channels.manage"])]);
    let blotter = window(&opened, "blotter");
    let plain = look(&desk, &blotter).unwrap();
    assert_eq!(
        (
            plain.title.as_str(),
            plain.by_agent,
            plain.icon,
            plain.border
        ),
        ("Blotter", false, None, None)
    );
    let ChannelMenu {
        title: name,
        channels,
        current,
    } = plain.menu.clone().unwrap();
    assert_eq!((name.as_str(), current), ("C&hannel", None));
    assert_eq!(channels.len(), 9);
    assert_eq!(channels[0], (None, "No channel".to_owned()));
    assert_eq!(channels[1], (Some(ONE.to_owned()), "Channel 1".to_owned()));

    let by_picker = Caller::Module(window(&opened, "acme.picker"));
    join(&desk, &by_picker, &blotter, &json!(ONE)).ok();
    let on = look(&desk, &blotter).unwrap();
    let one = ChannelIcon {
        color: RED,
        glyph: '1',
    };
    assert_eq!(
        (on.title.as_str(), on.icon, on.border),
        ("Blotter", Some(one), None)
    );
    assert_eq!(on.menu.unwrap().current.as_deref(), Some(ONE));

    pick(&desk, &blotter, Some(TWO));
    assert_eq!(number(&desk, &blotter), Some('2'));
    pick(&desk, &blotter, Some(TWO));
    assert_eq!(look(&desk, &blotter), None, "it is there already");
    pick(&desk, &blotter, None);
    assert_eq!(look(&desk, &blotter), Some(plain));
}

#[test]
fn a_new_window_says_the_channel_it_starts_on() {
    let (desk, opened) = started(&[picker("acme.picker", &["channels.manage"])]);
    let by_picker = Caller::Module(window(&opened, "acme.picker"));
    let (ladder, _) = launch_ladder(&desk, &ladder());
    join(&desk, &by_picker, &ladder.instance, &json!(TWO)).ok();
    assert_eq!(look(&desk, &ladder.instance), None, "it is still opening");
    desk.opened(&ladder.instance);
    assert_eq!(number(&desk, &ladder.instance), Some('2'));
    let again = HostEvent::Rebuilt(ladder.instance.clone());
    desk.runtime.on_host_event(&again).unwrap();
    assert_eq!(
        number(&desk, &ladder.instance),
        Some('2'),
        "nor does its new window lose it"
    );
}

#[test]
fn nobody_picks_a_channel_while_the_desk_is_locked() {
    let (desk, opened) = signed_in_with(&[]);
    let blotter = window(&opened, "blotter");
    desk.idle();
    desk.host.looks();
    pick(&desk, &blotter, Some(ONE));
    assert_eq!(look(&desk, &blotter), None);
    desk.come_back();
    pick(&desk, &blotter, Some(ONE));
    assert_eq!(number(&desk, &blotter), Some('1'));
}

#[test]
fn a_window_shows_its_channel_as_the_desk_and_then_the_user_have_it() {
    let manifest = showing(&json!({ "icon": false, "name": true, "border": true }));
    let modules = registry_of(&manifest, &[settings_page()]);
    let (desk, opened) = start(desk_with(manifest, modules, Arc::default(), None));
    let (page, blotter) = (window(&opened, "acme.settings"), window(&opened, "blotter"));
    pick(&desk, &blotter, Some(ONE));
    let by_desk = look(&desk, &blotter).unwrap();
    assert_eq!(
        (by_desk.title.as_str(), by_desk.icon, by_desk.border),
        ("Blotter (Channel 1)", None, Some(RED))
    );

    for (name, value) in [
        ("channelIcon", true),
        ("channelName", false),
        ("channelBorder", false),
    ] {
        set_any(&desk, &page, &format!("qordia.desk.{name}"), &json!(value)).ok();
    }
    assert_eq!(look(&desk, &blotter), None, "in the next tick, all at once");
    desk.runtime.tick();
    let [by_user] = <[WindowLook; 1]>::try_from(looks_of(&desk, &blotter)).unwrap();
    assert_eq!((by_user.title.as_str(), by_user.border), ("Blotter", None));
    assert_eq!(by_user.icon.map(|icon| icon.glyph), Some('1'));
}

#[test]
fn the_agent_that_changed_a_window_goes_before_its_channel() {
    let desk = desk_with_agents();
    let (agent, blotter) = (desk.joined("assistant"), desk.open("blotter"));
    pick(&desk, &blotter, Some(ONE));
    let to = json!({ "instanceId": blotter.as_str(), "action": "move", "x": 1, "y": 1 });
    call(&desk, &agent, "arrange_windows", &to);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    desk.wait(Duration::from_secs(2));
    // Another channel is no other mark, so it does not last longer.
    pick(&desk, &blotter, Some(TWO));
    let marked = look(&desk, &blotter).unwrap();
    assert_eq!(
        (marked.title.as_str(), marked.by_agent, marked.border),
        ("Blotter (changed by assistant)", true, None)
    );
    assert_eq!(
        marked.icon.map(|icon| icon.glyph),
        Some('2'),
        "it shows both"
    );
    assert_eq!(marked.menu.unwrap().current.as_deref(), Some(TWO));
    desk.wait(Duration::from_secs(1));
    goes_to(&desk, &blotter);
    let after = look(&desk, &blotter).unwrap();
    assert_eq!((after.title.as_str(), after.by_agent), ("Blotter", false));
}

#[test]
fn an_app_may_leave_its_channel_out() {
    let hides = |manifest: &mut Value| {
        manifest["apps"][0]["window"]["showChannel"] = json!(false);
    };
    let desk = desk_for(fixture_with(hides), Arc::default());
    let blotter = desk.open("blotter");
    let plain = WindowLook {
        title: "Blotter".to_owned(),
        by_agent: false,
        icon: None,
        border: None,
        tab: TabLook {
            title: "Blotter".to_owned(),
            icon: None,
            channel: None,
        },
        menu: None,
    };
    assert_eq!(look(&desk, &blotter), Some(plain.clone()));
    pick(&desk, &blotter, Some(ONE));
    assert_eq!(look(&desk, &blotter), Some(plain));
    let listed = desk.call(&blotter, Command::ListWindows, &json!({})).ok();
    assert_eq!(listed[0]["channel"], ONE, "it is on it all the same");
}

#[test]
fn windows_say_it_in_the_locale_the_user_picks() {
    let french = [
        ("qordia.desk.onChannel", "{channel} : {title}"),
        ("qordia.desk.channelMenu", "C&anal"),
        ("qordia.desk.noChannel", "Aucun canal"),
    ];
    let manifest = showing(&json!({ "name": true }));
    let mut modules = registry_of(&manifest, &[settings_page()]);
    modules.set_locales(["en", "fr"]);
    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    desk.runtime = desk.runtime.with_strings(in_french(&french), None);
    let (desk, opened) = start(desk);
    let (page, blotter) = (window(&opened, "acme.settings"), window(&opened, "blotter"));
    pick(&desk, &blotter, Some(ONE));
    let title = look(&desk, &blotter).unwrap().title;
    assert_eq!(title, "Blotter (Channel 1)");

    set_any(&desk, &page, "qordia.desk.locale", &json!("fr")).ok();
    desk.runtime.tick();
    let shown = look(&desk, &blotter).unwrap();
    assert_eq!(shown.title, "Channel 1 : Blotter");
    let menu = shown.menu.unwrap();
    assert_eq!(
        (menu.title.as_str(), &*menu.channels[0].1),
        ("C&anal", "Aucun canal")
    );
    desk.runtime.tick();
    assert_eq!(look(&desk, &blotter), None, "once is enough");
}
