//! What an agent may have of what other apps send.

use qordia_fdc3::Given;
use qordia_types::fdc3::IntentResult;
use qordia_types::manifest_v1::ClipboardReach;
use serde_json::{Value, json};

use crate::support::grant;

#[test]
fn an_agent_has_only_what_it_declares_from_apps_users_may_copy_out_of() {
    let grant = grant(&[]);
    let allow = Some(ClipboardReach::Allow);
    let has = |channel, context_type, reach: Option<ClipboardReach>| {
        let given = Given::Context {
            channel,
            context_type,
            source: "prices",
        };
        grant.may_have(given, |source| reach.filter(|_| source == "prices"))
    };
    for (channel, context_type, may) in [
        ("fdc3.channel.1", Some("fdc3.instrument"), true),
        ("fdc3.channel.8", Some("fdc3.instrument"), true),
        ("fdc3.channel.1", Some("fdc3.order"), false),
        ("fdc3.channel.1", None, true),
        ("acme.orders", Some("fdc3.order"), true),
        ("acme.orders", Some("fdc3.instrument"), false),
        ("acme.orders", None, true),
        ("acme.alerts", Some("acme.alert"), false),
        ("acme.alerts", None, false),
        ("acme.other", None, false),
    ] {
        let case = format!("{context_type:?} on {channel}");
        assert_eq!(has(channel, context_type, allow), may, "{case}");
        for reach in [
            Some(ClipboardReach::Desk),
            Some(ClipboardReach::App),
            Some(ClipboardReach::Block),
            None,
        ] {
            assert!(!has(channel, context_type, reach), "{case}, {reach:?}");
        }
    }
    assert!(!grant.may_have(Given::Opening, |_| allow));
}

#[test]
fn an_agent_has_the_results_of_its_intents_but_no_channel() {
    let grant = grant(&[]);
    let has = |result: Value, reach| {
        let result: IntentResult = serde_json::from_value(result).unwrap();
        let given = Given::Result {
            source: "prices",
            result: &result,
        };
        grant.may_have(given, |_| Some(reach))
    };
    let context = json!({ "context": { "type": "acme.price" } });
    assert!(has(context.clone(), ClipboardReach::Allow));
    assert!(!has(context, ClipboardReach::Desk));
    assert!(has(json!({}), ClipboardReach::Allow));
    let channel = json!({ "channel": { "id": "c", "type": "private" } });
    assert!(!has(channel, ClipboardReach::Allow));
}
