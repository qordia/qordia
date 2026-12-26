//! The windows that an agent changed say so, until their user goes to them.

use core::time::Duration;

use qordia_core::InstanceId;
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::{HostEvent, Keyboard};
use serde_json::json;

use crate::agent_tools::call;
use crate::agents::{instrument, sent_to};
use crate::approvals::{answer, desk, open_ladder};
use crate::dressing::looks_of;
use crate::hotkeys::focus;
use crate::layouts::opened;
use crate::support::Desk;

const CHANGED: &str = "Blotter (changed by assistant)";

/// How the window of `instance` was asked to look since the last look: its title, and whether an
/// agent changed it.
fn looks(desk: &Desk, instance: &InstanceId) -> Vec<(String, bool)> {
    let asked = looks_of(desk, instance).into_iter();
    asked.map(|look| (look.title, look.by_agent)).collect()
}

/// The host reports that the window of `instance` has the keyboard.
pub(crate) fn goes_to(desk: &Desk, instance: &InstanceId) {
    for focused in [false, true] {
        focus(desk, instance, focused);
    }
}

#[test]
fn a_window_an_agent_moved_is_marked_until_its_user_goes_to_it() {
    let desk = desk();
    let (agent, blotter) = (desk.joined("assistant"), desk.open("blotter"));
    desk.host.looks();
    let to = json!({ "instanceId": blotter.as_str(), "action": "move", "x": 1, "y": 1 });
    call(&desk, &agent, "arrange_windows", &to);
    assert_eq!(looks(&desk, &blotter), []);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let marked = (CHANGED.to_owned(), true);
    assert_eq!(looks(&desk, &blotter), std::slice::from_ref(&marked));

    desk.wait(Duration::from_millis(2_999));
    goes_to(&desk, &blotter);
    assert_eq!(looks(&desk, &blotter), [], "too soon to have been seen");
    desk.runtime
        .on_host_event(&HostEvent::Rebuilt(blotter.clone()))
        .unwrap();
    assert_eq!(looks(&desk, &blotter), [marked], "its new window too");
    desk.wait(Duration::from_secs(3));
    goes_to(&desk, &blotter);
    assert_eq!(looks(&desk, &blotter), [("Blotter".to_owned(), false)]);
    goes_to(&desk, &blotter);
    assert_eq!(looks(&desk, &blotter), []);
}

#[test]
fn a_window_an_agent_opens_is_marked_and_leaves_the_keyboard() {
    let desk = desk();
    let agent = desk.joined("assistant");
    desk.host.take();
    open_ladder(&desk, &agent);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let asked = desk.host.take();
    let spec = opened(&asked)[0];
    assert_eq!(spec.keyboard, Keyboard::Later);
    desk.opened(&spec.instance);
    let title = "Price Ladder (changed by assistant)".to_owned();
    assert_eq!(looks(&desk, &spec.instance), [(title, true)]);

    let own = desk.open("ladder");
    assert_eq!(looks(&desk, &own), [("Price Ladder".to_owned(), false)]);
}

#[test]
fn a_window_that_an_agents_context_reached_is_marked() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let (blotter, chart) = (desk.joined("blotter"), desk.joined("chart"));
    let listen = json!({ "channelId": "fdc3.channel.1", "contextType": null });
    desk.post(&blotter, "addContextListenerRequest", &listen);
    sent_to(&desk, &blotter);
    desk.host.looks();
    let input = json!({ "channelId": "fdc3.channel.1", "context": instrument() });
    call(&desk, &agent, "share_context", &input);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    assert_eq!(sent_to(&desk, &blotter)[0]["context"], instrument());
    let asked = desk.host.looks();
    let marks = |of: &InstanceId| {
        let marked = asked.iter().filter(|(_, look)| look.by_agent);
        marked.filter(|(dressed, _)| dressed == of).count()
    };
    assert_eq!((marks(&blotter), marks(&chart), marks(&agent)), (1, 0, 0));
}
