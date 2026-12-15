//! Apps of `type` `other`: they join over the local bridge and are never launched, so they are
//! offered for intents only while they run, as modules are.

use qordia_core::InstanceId;
use serde_json::{Value, json};

use crate::support::{Desk, apps, kinds, listen_for, never_opened, raise_unlaunched};

/// A desk with a blotter and a pricing service, `prices`, that runs outside it.
fn desk() -> (Desk, InstanceId) {
    let text = r#"{"platform": {"id": "d", "name": "D"}, "apps": [
        {"appId": "blotter", "title": "Blotter", "type": "web", "details": {"url": "blotter/index.html"}},
        {"appId": "prices", "title": "Prices", "type": "other", "details": {},
         "interop": {"intents": {"listensFor": {"GetPrice": {"contexts": ["fdc3.instrument"]}}}}}
    ]}"#;
    let mut desk = Desk::of(text, &[]);
    let blotter = desk.connect("b1", "blotter");
    (desk, blotter)
}

fn raise_at(desk: &mut Desk, from: &InstanceId, target: &Value) -> Vec<(String, Value)> {
    raise_unlaunched(desk, from, "GetPrice", target)
}

#[test]
fn an_app_of_type_other_is_described_but_never_opened() {
    let (mut desk, blotter) = desk();
    assert_eq!(
        never_opened(&mut desk, &blotter, "prices")["title"],
        "Prices"
    );
}

#[test]
fn an_app_of_type_other_handles_intents_only_while_it_runs() {
    let (mut desk, blotter) = desk();
    let target = json!({ "appId": "prices" });
    let refused = raise_at(&mut desk, &blotter, &target);
    assert_eq!(refused[0].1["payload"]["error"], "TargetAppUnavailable");
    let find = json!({ "intent": "GetPrice" });
    let none = desk.error(&blotter, "findIntentRequest", &find);
    assert_eq!(none, "NoAppsFound");
    let prices = desk.connect("p1", "prices");
    listen_for(&mut desk, &prices, "GetPrice");
    let found = desk.answer(&blotter, "findIntentRequest", &find);
    assert_eq!(apps(&found["appIntent"]), ["prices/p1"]);
    let raised = raise_at(&mut desk, &blotter, &target);
    let expected = [("p1", "intentEvent"), ("b1", "raiseIntentResponse")];
    assert_eq!(kinds(&raised), expected);
}

#[test]
fn an_intent_raised_at_an_app_of_type_other_goes_to_a_program_that_listens() {
    let (mut desk, blotter) = desk();
    desk.connect("p1", "prices");
    let listening = desk.connect("p2", "prices");
    listen_for(&mut desk, &listening, "GetPrice");
    let raised = raise_at(&mut desk, &blotter, &json!({ "appId": "prices" }));
    let expected = [("p2", "intentEvent"), ("b1", "raiseIntentResponse")];
    assert_eq!(kinds(&raised), expected);
}
