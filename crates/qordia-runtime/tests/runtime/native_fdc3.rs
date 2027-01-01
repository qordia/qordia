//! Native apps and FDC3: how the desktop agent starts one, gives a context to one in its arguments, and
//! has one that speaks FDC3 join the desk as the instance that it started, and join again.

use std::sync::Arc;

use qordia_core::{Classify, InstanceId, Limit};
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::fakes::AskedNative;
use qordia_runtime::{Became, Caller, Joining, NotStarted, RuntimeError, TICK};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::AuditType;
use serde_json::{Value, json};

use crate::agents::{instrument, join_red, sent_to};
use crate::bridge::AS_APP;
use crate::channels::{picker, programs};
use crate::choices::choose;
use crate::choosing::{
    answer, asked, desk_with_modules, listen as listen_choices, resolver, start, window,
};
use crate::layouts::CHANNEL;
use crate::natives::{RISK, becomes, begun, begun_with, open, records, signed_in_to, started};
use crate::support::{Desk, app, desk_for, fixture_with, sign_in, sign_out};

/// Adds `risk`, of which one runs at a time and which speaks FDC3, and `charts`, which takes an
/// instrument in its arguments.
pub(crate) fn push_natives(manifest: &mut Value) {
    let native = |id: &str, intent: &str, runs: Value| {
        json!({ "appId": id, "title": id.to_uppercase(), "type": "native",
            "details": { "path": RISK, "arguments": "--desk main" }, "native": runs,
            "interop": { "intents": { "listensFor": {
                intent: { "contexts": ["fdc3.instrument"] } } } } })
    };
    let contexts = json!({ "fdc3.instrument": ["--symbol={id.ticker}"] });
    let apps = [
        native(
            "risk",
            "ViewRisk",
            json!({ "instances": "one", "fdc3": true }),
        ),
        native("charts", "ViewCharts", json!({ "contexts": contexts })),
    ];
    manifest["apps"].as_array_mut().unwrap().extend(apps);
}

fn manifest() -> Manifest {
    fixture_with(push_natives)
}

/// A desk with the native apps, and the blotter, which speaks FDC3.
fn desk() -> (Desk, InstanceId) {
    let desk = desk_for(manifest(), Arc::default());
    desk.processes.open();
    let blotter = desk.joined("blotter");
    desk.sent.take();
    (desk, blotter)
}

pub(crate) fn raise(desk: &Desk, from: &InstanceId, intent: &str, id: &str, context: &Value) {
    let raise = json!({ "intent": intent, "app": { "appId": id }, "context": context });
    desk.post(from, "raiseIntentRequest", &raise);
}

/// The payload of the one message that the windows got.
fn told(desk: &Desk) -> Value {
    desk.one_sent().1["payload"].take()
}

/// How the program that the desk started as `instance` joins it.
fn as_started(instance: &InstanceId) -> Joining<'_> {
    Joining {
        instance: Some(instance),
        ..AS_APP
    }
}

/// The program that the desk started as `instance` of the app `id` joins it.
pub(crate) fn join(desk: &Desk, id: &str, instance: &InstanceId) {
    let joined = desk
        .runtime
        .bridge_join(&app(id), as_started(instance), |_| {});
    let (joined, metadata) = joined.unwrap();
    assert_eq!(&joined, instance);
    assert_eq!(metadata.instance_id.as_deref(), Some(instance.as_str()));
}

fn listen(desk: &Desk, from: &InstanceId, intent: &str) {
    desk.post(
        from,
        "addIntentListenerRequest",
        &json!({ "intent": intent }),
    );
}

/// What the bridge sent the programs, by type.
fn heard(desk: &Desk) -> Vec<Value> {
    let sent = desk.bridge.sent.take().into_iter();
    sent.map(|(_, mut message)| message["type"].take())
        .collect()
}

/// Has `from` raise `ViewRisk` at the risk program, which the desk starts for it and which joins.
fn risk(desk: &Desk, from: &InstanceId) -> InstanceId {
    raise(desk, from, "ViewRisk", "risk", &instrument());
    let risk = begun(desk);
    becomes(desk, &risk, Became::Started(RISK.to_owned()));
    join(desk, "risk", &risk);
    risk
}

#[test]
fn an_intent_starts_a_connected_program_which_gets_it_once_it_listens() {
    let (desk, blotter) = desk();
    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    let risk = begun(&desk);
    becomes(&desk, &risk, Became::Started(RISK.to_owned()));
    assert_eq!(desk.sent.take(), [], "it has not joined yet");
    join(&desk, "risk", &risk);
    listen(&desk, &risk, "ViewRisk");
    let mut heard_by_it = heard(&desk);
    heard_by_it.sort_by_key(ToString::to_string);
    assert_eq!(heard_by_it, ["addIntentListenerResponse", "intentEvent"]);
    let resolution = &told(&desk)["intentResolution"];
    assert_eq!(resolution["source"]["instanceId"], risk.as_str());

    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    assert_eq!(desk.processes.asked(), [], "it runs already");
    assert_eq!(heard(&desk), ["intentEvent"]);
}

#[test]
fn a_context_fills_the_arguments_and_the_intent_succeeds_once_the_program_runs() {
    let (desk, blotter) = desk();
    for asked in ["raise", "open"] {
        if asked == "open" {
            let open = json!({ "app": { "appId": "charts" }, "context": instrument() });
            desk.post(&blotter, "openRequest", &open);
        } else {
            raise(&desk, &blotter, "ViewCharts", "charts", &instrument());
        }
        let (instance, arguments) = begun_with(&desk);
        assert_eq!(arguments, ["--desk", "main", "--symbol=AAPL"]);
        assert_eq!(desk.sent.take(), [], "it does not run yet");
        becomes(&desk, &instance, Became::Started(RISK.to_owned()));
        let sent = desk.sent.take();
        assert_ne!(sent, []);
        let mut payloads = sent.iter().map(|(_, message)| &message["payload"]);
        assert!(payloads.all(|it| it.get("error").is_none()), "{sent:?}");
    }
    let launched = records(&desk);
    assert!(launched.iter().all(|it| it.type_ == AuditType::AppLaunched));
    assert!(!serde_json::to_string(&launched).unwrap().contains("AAPL"));
}

#[test]
fn a_value_that_may_not_fill_an_argument_starts_nothing() {
    let (desk, blotter) = desk();
    let two_lines = json!({ "type": "fdc3.instrument", "id": { "ticker": "a\nb" } });
    raise(&desk, &blotter, "ViewCharts", "charts", &two_lines);
    assert_eq!(desk.processes.asked(), []);
    assert_eq!(told(&desk)["error"], "IntentDeliveryFailed");
    let [record] = <[_; 1]>::try_from(records(&desk)).unwrap();
    assert_eq!(record.type_, AuditType::AppRejected);
    assert_eq!(record.code, Some(ErrorCode::InvalidInput));
}

#[test]
fn a_program_that_does_not_start_or_ends_before_it_joins_fails_what_waits() {
    let (desk, blotter) = desk();
    let why = NotStarted {
        code: ErrorCode::NotFound,
        reason: "there is no such program".to_owned(),
        path: RISK.to_owned(),
    };
    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    becomes(&desk, &begun(&desk), Became::Refused(why));
    assert_eq!(told(&desk)["error"], "IntentDeliveryFailed");

    desk.post(
        &blotter,
        "openRequest",
        &json!({ "app": { "appId": "risk" } }),
    );
    let risk = begun(&desk);
    becomes(&desk, &risk, Became::Started(RISK.to_owned()));
    becomes(&desk, &risk, Became::Ended);
    assert_eq!(told(&desk)["error"], "ErrorOnLaunch");
}

#[test]
fn a_program_of_which_one_runs_that_the_agent_cannot_reach_fails_at_once() {
    let (desk, blotter) = desk();
    let chart = desk.open("chart");
    let risk = started(&desk, &chart, "risk");
    desk.sent.take();
    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    assert_eq!(desk.processes.asked(), [], "no second one starts");
    assert_eq!(told(&desk)["error"], "IntentDeliveryFailed");

    desk.processes.becomes(&risk, Became::Ended);
    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    assert_ne!(
        begun(&desk),
        risk,
        "it has ended, which the desk is yet to hear"
    );
}

#[test]
fn a_program_that_could_not_join_does_not_start() {
    let desk = desk_for(manifest(), Arc::default());
    let blotter = desk.joined("blotter");
    desk.sent.take();
    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    assert_eq!(desk.processes.asked(), [], "the bridge is not open");
    assert_eq!(told(&desk)["error"], "IntentDeliveryFailed");
    let [record] = <[_; 1]>::try_from(records(&desk)).unwrap();
    assert_eq!(record.code, Some(ErrorCode::Unavailable));
}

#[test]
fn a_program_joins_again_as_the_same_instance_on_the_channel_that_it_was_on() {
    let (desk, blotter) = desk();
    let risk = risk(&desk, &blotter);
    join_red(&desk, &risk);
    let channel = |desk: &Desk| {
        sent_to(desk, &risk);
        desk.post(&risk, "getCurrentChannelRequest", &json!({}));
        sent_to(desk, &risk).pop().unwrap()["channel"]["id"].take()
    };
    // The desk may learn of the end of its connection before it joins again, or not.
    for left in [true, false] {
        if left {
            desk.runtime.bridge_left(&risk);
        }
        join(&desk, "risk", &risk);
        let replaced = desk.bridge.take_ended().into_iter();
        let replaced: Vec<_> = replaced.map(|(_, why)| why.code).collect();
        let expected: &[_] = if left { &[] } else { &[ErrorCode::Conflict] };
        assert_eq!(replaced, expected);
        assert_eq!(channel(&desk), CHANNEL);
    }
}

#[test]
fn programs_are_listed_in_the_order_that_they_joined() {
    let manifest = fixture_with(|manifest| {
        push_natives(manifest);
        let apps = manifest["apps"].as_array_mut().unwrap();
        let risk = apps.iter_mut().find(|app| app["appId"] == "risk").unwrap();
        risk["native"]["instances"] = json!("many");
    });
    let desk = desk_with_modules(manifest, &[picker("acme.picker", &["channels.manage"])]);
    desk.processes.open();
    let (desk, opened) = start(desk);
    let chart = desk.open("chart");
    desk.processes.asked();
    let [first, second] = [(); 2].map(|()| started(&desk, &chart, "risk"));
    join(&desk, "risk", &second);
    join(&desk, "risk", &first);
    let by_picker = Caller::Module(window(&opened, "acme.picker"));
    let listed = programs(&desk, &by_picker).ok();
    let listed = listed.as_array().unwrap().iter();
    let listed: Vec<_> = listed
        .map(|it| it["instanceId"].as_str().unwrap())
        .collect();
    assert_eq!(listed, [second.as_str(), first.as_str()]);
}

#[test]
fn a_program_that_has_ended_does_not_join_again() {
    let (desk, blotter) = desk();
    let risk = risk(&desk, &blotter);
    desk.processes.becomes(&risk, Became::Ended);
    // The desk hears of the end later.
    for _ in 0..2 {
        let gone = desk
            .runtime
            .bridge_join(&app("risk"), as_started(&risk), |_| {});
        assert_eq!(gone, Err(RuntimeError::NotRunning(app("risk"))));
        desk.runtime.tick();
    }
}

#[test]
fn a_connected_program_that_ends_is_gone_from_the_desk() {
    let (desk, blotter) = desk();
    let risk = risk(&desk, &blotter);
    becomes(&desk, &risk, Became::Ended);
    let closed = desk.bridge.take_ended();
    assert_eq!(
        closed.len(),
        1,
        "what it left behind has no connection: {closed:?}"
    );
    desk.sent.take();
    raise(&desk, &blotter, "ViewRisk", "risk", &instrument());
    assert_ne!(begun(&desk), risk);
}

#[test]
fn a_program_joins_only_for_the_user_that_the_desk_started_it_for() {
    let (desk, chart) = signed_in_to(push_natives);
    let risk = started(&desk, &chart, "risk");
    join(&desk, "risk", &risk);
    sign_out(&desk);
    desk.user.set("bob");
    sign_in(&desk);
    let refused = desk
        .runtime
        .bridge_join(&app("risk"), as_started(&risk), |_| {});
    assert_eq!(refused, Err(RuntimeError::AnotherUser(app("risk"))));
}

#[test]
fn a_program_that_the_user_started_outside_the_desk_joins_as_another_instance() {
    let (desk, _) = desk();
    let (first, _) = desk
        .runtime
        .bridge_join(&app("risk"), AS_APP, |_| {})
        .unwrap();
    let (second, _) = desk
        .runtime
        .bridge_join(&app("risk"), AS_APP, |_| {})
        .unwrap();
    assert_ne!(first, second);
    let charts = desk.runtime.bridge_join(&app("charts"), AS_APP, |_| {});
    assert_eq!(
        charts.unwrap_err().code(),
        ErrorCode::InvalidInput,
        "it speaks no FDC3"
    );
}

#[test]
fn a_desk_full_of_programs_has_room_for_one_that_joins_again() {
    let (desk, blotter) = desk();
    let risk = risk(&desk, &blotter);
    for _ in 1..Limit::BridgeClients.max() {
        desk.runtime
            .bridge_join(&app("risk"), AS_APP, |_| {})
            .unwrap();
    }
    let full = desk.runtime.bridge_join(&app("risk"), AS_APP, |_| {});
    assert_eq!(full.unwrap_err().code(), ErrorCode::LimitExceeded);
    join(&desk, "risk", &risk);
}

#[test]
fn opening_a_connected_program_from_the_platform_is_as_for_any_native_app() {
    let (desk, blotter) = desk();
    let risk = risk(&desk, &blotter);
    let chart = desk.open("chart");
    assert_eq!(
        open(&desk, &chart, "risk").ok()["instanceId"],
        risk.as_str()
    );
    assert_eq!(desk.processes.asked(), [AskedNative::Front(risk)]);
    let apps = desk.call(&chart, Command::ListApps, &json!({})).ok();
    assert!(apps.to_string().contains("RISK"));
}

#[test]
fn the_user_picks_a_new_native_app_only_if_it_can_start() {
    let desk = desk_with_modules(manifest(), &[resolver("acme.resolver")]);
    let (desk, opened) = start(desk);
    let resolver = window(&opened, "acme.resolver");
    listen_choices(&desk, &resolver, true).ok();
    let apps = ["risk", "prices"].map(|id| json!({ "appId": id }));
    let options = json!([{ "intent": { "name": "ViewRisk" }, "apps": apps }]);
    let choose = || choose(&desk, &window(&opened, "blotter"), &options);
    let picks_risk = || {
        let raised = choose();
        let id = asked(&desk, &resolver);
        answer(&desk, &resolver, id, Some(0)).ok();
        assert_eq!(raised.ok()["appId"], json!({ "appId": "risk" }));
    };
    picks_risk();

    desk.processes.asked();
    desk.processes
        .found(&app("risk"), Some("there is no program"));
    desk.wait(TICK);
    for looks in [vec![AskedNative::Check(app("risk"))], vec![]] {
        assert!(choose().ok().is_null(), "there is nothing to choose");
        assert_eq!(desk.processes.asked(), looks, "it looks again, once");
    }
    desk.processes.found(&app("risk"), None);
    desk.wait(TICK);
    picks_risk();
}
