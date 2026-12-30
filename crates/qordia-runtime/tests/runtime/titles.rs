//! Windows that have the titles of their pages.

use core::time::Duration;
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::{HostEvent, PageTitle};
use serde_json::{Value, json};

use crate::agent_tools::call;
use crate::agents::{desk_with, listed};
use crate::approvals::answer;
use crate::dressing::{look, pick};
use crate::layouts::{CHANNEL, open, opened};
use crate::support::{Desk, app, desk_for, fixture_with};

/// The windows of the ladder have the titles of their pages, and windows name their channels.
fn follow(manifest: &mut Value) {
    listed(manifest, "ladder")["window"] = json!({ "title": "page" });
    manifest["theme"]["channels"] = json!({ "name": true });
}

fn desk() -> Desk {
    desk_for(fixture_with(follow), Arc::default())
}

fn is_titled(desk: &Desk, instance: &InstanceId, title: Option<&str>) {
    let titled = HostEvent::Titled {
        instance: instance.clone(),
        title: title.map(|title| PageTitle(title.to_owned())),
    };
    desk.runtime.on_host_event(&titled).unwrap();
}

/// What the window of `instance` was last asked to be called, and its tab, since the last look.
fn shown(desk: &Desk, instance: &InstanceId) -> Option<[String; 2]> {
    look(desk, instance).map(|look| [look.title, look.tab.title])
}

fn both(title: &str) -> [String; 2] {
    [title.to_owned(), title.to_owned()]
}

#[test]
fn a_window_has_the_title_of_its_page() {
    let desk = desk();
    desk.open("blotter");
    let requests = desk.host.take();
    assert!(!opened(&requests)[0].page_title, "only for those that ask");
    let ladder = open(&desk, "ladder");
    assert_eq!(shown(&desk, &ladder), Some(both("Price Ladder")));
    is_titled(&desk, &ladder, Some("AAPL"));
    assert_eq!(shown(&desk, &ladder), Some(both("AAPL")));
    pick(&desk, &ladder, Some(CHANNEL));
    let on_channel = ["AAPL (Channel 1)", "AAPL"].map(str::to_owned);
    assert_eq!(shown(&desk, &ladder), Some(on_channel));
    pick(&desk, &ladder, None);
    desk.wait(Duration::from_secs(1));

    let windows = desk.call(&open(&desk, "dock"), Command::ListWindows, &json!({}));
    let windows = windows.ok().to_string();
    assert!(windows.contains("Price Ladder") && !windows.contains("AAPL"));

    is_titled(&desk, &ladder, None);
    assert_eq!(shown(&desk, &ladder), Some(both("Price Ladder")));
}

#[test]
fn a_page_changes_the_title_of_its_window_once_a_second() {
    let desk = desk();
    let ladder = open(&desk, "ladder");
    is_titled(&desk, &ladder, Some("1"));
    assert_eq!(shown(&desk, &ladder), Some(both("1")));
    is_titled(&desk, &ladder, Some("1"));
    is_titled(&desk, &ladder, Some("2"));
    desk.wait(Duration::from_millis(999));
    is_titled(&desk, &ladder, Some("3"));
    assert_eq!(shown(&desk, &ladder), None, "too soon");
    desk.wait(Duration::from_millis(1));
    assert_eq!(shown(&desk, &ladder), Some(both("3")));
    desk.wait(Duration::from_secs(1));
    assert_eq!(shown(&desk, &ladder), None, "it has not changed");
}

#[test]
fn a_window_opens_with_the_title_its_page_has_by_then() {
    let desk = desk();
    let ladder = desk.runtime.launch_app(&app("ladder")).unwrap();
    is_titled(&desk, &ladder, Some("AAPL"));
    assert_eq!(shown(&desk, &ladder), None);
    desk.opened(&ladder);
    assert_eq!(shown(&desk, &ladder), Some(both("AAPL")));
    desk.runtime
        .on_host_event(&HostEvent::Closed(ladder.clone()))
        .unwrap();
    is_titled(&desk, &ladder, Some("MSFT"));
    assert_eq!(shown(&desk, &ladder), None);
}

#[test]
fn a_window_that_an_agent_changed_has_the_title_of_its_app() {
    let desk = desk_with(|manifest| {
        follow(manifest);
        listed(manifest, "assistant")["agent"]["tools"] = json!(["arrange_windows"]);
    });
    let (agent, ladder) = (desk.joined("assistant"), open(&desk, "ladder"));
    is_titled(&desk, &ladder, Some("Blotter"));
    let to = json!({ "instanceId": ladder.as_str(), "action": "move", "x": 1, "y": 1 });
    call(&desk, &agent, "arrange_windows", &to);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    assert_eq!(
        shown(&desk, &ladder),
        Some(both("Price Ladder (changed by assistant)"))
    );
}
