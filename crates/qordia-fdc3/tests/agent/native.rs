//! Native apps: programs that the desk starts. Some speak FDC3 and join as a page does, and the runtime
//! gives the others their context itself.

use core::time::Duration;

use qordia_core::{InstanceId, Limit};
use qordia_fdc3::{Input, Launch};
use serde_json::{Value, json};

use crate::apps::listen;
use crate::support::{Desk, INSTRUMENT, NOBODY, Sent, apps, instrument, kinds, listen_for, sent};

const LATE: Duration = Duration::from_secs(30);

/// A desk with a blotter, `b1`, and three native apps: `terminal` and `risk` speak FDC3, of which
/// `risk` runs once at a time, and `charts` takes a context as arguments.
fn desk() -> (Desk, InstanceId) {
    let native = |id: &str, intent: &str, native: Value| {
        json!({"appId": id, "title": id, "type": "native", "details": {"path": "a.exe"},
            "interop": {"intents": {"listensFor": {intent: {"contexts": ["fdc3.instrument"]}}}},
            "native": native})
    };
    let text = json!({"platform": {"id": "d", "name": "D"}, "apps": [
        {"appId": "blotter", "title": "Blotter", "type": "web", "details": {"url": "blotter/index.html"}},
        native("terminal", "ViewQuote", json!({"fdc3": true})),
        native("risk", "ViewRisk", json!({"fdc3": true, "instances": "one"})),
        native("charts", "ViewChart", json!({"contexts": {"fdc3.instrument": ["{id.ticker}"]}})),
    ]});
    let mut desk = Desk::of(&text.to_string(), &[]);
    let blotter = desk.connect("b1", "blotter");
    (desk, blotter)
}

/// Raises `intent` with an instrument at no app in particular.
fn raise(desk: &mut Desk, from: &InstanceId, intent: &str) -> (Vec<Sent>, Option<Launch>) {
    desk.raise(from, Some(intent), &instrument("AAPL"), &Value::Null)
}

fn open(desk: &mut Desk, from: &InstanceId, app: &str) -> (Vec<Sent>, Option<Launch>) {
    let payload = json!({"app": {"appId": app}, "context": instrument("AAPL")});
    desk.open(from, &payload)
}

fn handed(desk: &mut Desk, launch: &Launch) -> Vec<Sent> {
    let instance = &launch.instance;
    sent(&desk.handle(Input::Handed { instance }).unwrap())
}

#[test]
fn a_program_that_speaks_fdc3_is_launched_and_waited_for_as_a_page_is() {
    let (mut desk, blotter) = desk();
    let (none, launch) = raise(&mut desk, &blotter, "ViewQuote");
    let launch = launch.unwrap();
    assert_eq!((none, launch.app.as_str()), (vec![], "terminal"));
    assert_eq!(desk.start(&launch), []);
    let to = launch.instance.as_str();
    let raised = listen_for(&mut desk, &launch.instance, "ViewQuote");
    let expected = [
        (to, "addIntentListenerResponse"),
        (to, "intentEvent"),
        ("b1", "raiseIntentResponse"),
    ];
    assert_eq!(kinds(&raised), expected);
}

#[test]
fn what_an_instance_was_launched_with_is_known_until_it_has_it() {
    let (mut desk, blotter) = desk();
    for launch in [
        raise(&mut desk, &blotter, "ViewChart").1.unwrap(),
        open(&mut desk, &blotter, "charts").1.unwrap(),
    ] {
        let with = desk.agent.launched_with(&launch.instance);
        assert_eq!(with.map(|it| &it.0), Some(&instrument("AAPL")));
        handed(&mut desk, &launch);
        assert_eq!(desk.agent.launched_with(&launch.instance), None);
    }
    let bare = json!({"app": {"appId": "charts"}});
    let launch = desk.open(&blotter, &bare).1.unwrap();
    assert_eq!(desk.agent.launched_with(&launch.instance), None);
}

#[test]
fn an_intent_handed_to_a_program_succeeds_with_an_empty_result() {
    let (mut desk, blotter) = desk();
    let launch = raise(&mut desk, &blotter, "ViewChart").1.unwrap();
    let input = Input::Handed {
        instance: &launch.instance,
    };
    let outbox = desk.handle(input).unwrap();
    let given: Vec<_> = outbox.delivered().collect();
    assert_eq!(given.len(), 1);
    let of = (given[0].to, given[0].context_type, given[0].intent);
    assert_eq!(of, (&launch.instance, "fdc3.instrument", Some("ViewChart")));
    let answers = sent(&outbox);
    let expected = [
        ("b1", "raiseIntentResponse"),
        ("b1", "raiseIntentResultResponse"),
    ];
    assert_eq!(kinds(&answers), expected);
    let source = json!({"appId": "charts", "instanceId": launch.instance.as_str()});
    let resolution = json!({"intent": "ViewChart", "source": source});
    assert_eq!(answers[0].1["payload"]["intentResolution"], resolution);
    let result = &answers[1].1["payload"];
    assert_eq!(result["intentResult"], json!({}));
    assert_eq!(result["resultMetadata"]["source"], source);
    assert_eq!(
        (desk.agent.results_owed(), desk.agent.deliveries_waiting()),
        (0, 0)
    );
}

#[test]
fn a_program_handed_its_context_never_connects_so_the_next_raise_starts_another() {
    let (mut desk, blotter) = desk();
    let first = open(&mut desk, &blotter, "charts").1.unwrap();
    let opened = handed(&mut desk, &first);
    assert_eq!(kinds(&opened), [("b1", "openResponse")]);
    let id = &opened[0].1["payload"]["appIdentifier"]["instanceId"];
    assert_eq!(id, first.instance.as_str());
    let charts = json!({"app": {"appId": "charts"}});
    let running = desk.answer(&blotter, "findInstancesRequest", &charts);
    assert_eq!(running["appIdentifiers"], json!(NOBODY));
    let second = raise(&mut desk, &blotter, "ViewChart").1.unwrap();
    assert_ne!(second.instance, first.instance);
}

#[test]
fn what_is_handed_to_nobody_who_waits_changes_nothing() {
    let (mut desk, blotter) = desk();
    let launch = raise(&mut desk, &blotter, "ViewChart").1.unwrap();
    desk.close(&blotter);
    assert_eq!(handed(&mut desk, &launch), []);
    assert_eq!(handed(&mut desk, &launch), []);
}

#[test]
fn a_program_that_gets_no_context_times_out_or_fails_to_launch() {
    let (mut desk, blotter) = desk();
    let bare = json!({"app": {"appId": "charts"}});
    desk.open(&blotter, &bare);
    let late = desk.tick(LATE);
    assert_eq!(late[0].1["payload"]["error"], "ApiTimeout");
    let launch = open(&mut desk, &blotter, "charts").1.unwrap();
    let refused = desk.close(&launch.instance);
    assert_eq!(refused[0].1["payload"]["error"], "ErrorOnLaunch");
    let launch = raise(&mut desk, &blotter, "ViewChart").1.unwrap();
    let refused = desk.close(&launch.instance);
    assert_eq!(refused[0].1["payload"]["error"], "IntentDeliveryFailed");
}

#[test]
fn an_app_that_runs_once_at_a_time_is_opened_once_also_while_it_starts() {
    let (mut desk, blotter) = desk();
    let launch = raise(&mut desk, &blotter, "ViewRisk").1.unwrap();
    let risk = json!({"appId": "risk"});
    let again = desk.raise(&blotter, Some("ViewRisk"), &instrument("MSFT"), &risk);
    assert_eq!(again, (vec![], None));
    assert_eq!(open(&mut desk, &blotter, "risk"), (vec![], None));
    desk.start(&launch);
    let to = launch.instance.as_str();
    let raised = listen_for(&mut desk, &launch.instance, "ViewRisk");
    let expected = [
        (to, "addIntentListenerResponse"),
        (to, "intentEvent"),
        ("b1", "raiseIntentResponse"),
        (to, "intentEvent"),
        ("b1", "raiseIntentResponse"),
    ];
    assert_eq!(kinds(&raised), expected);
    let opened = listen(
        &mut desk,
        &launch.instance,
        &Value::Null,
        &json!(INSTRUMENT),
    );
    assert!(
        kinds(&opened).contains(&("b1", "openResponse")),
        "{opened:?}"
    );
    let opened = open(&mut desk, &blotter, "risk");
    assert_eq!(
        kinds(&opened.0),
        [("b1", "openResponse"), (to, "broadcastEvent")]
    );
    assert_eq!(opened.1, None);
}

#[test]
fn an_app_that_runs_once_at_a_time_is_offered_once_and_is_never_new_while_it_runs() {
    let (mut desk, blotter) = desk();
    let find = json!({"intent": "ViewRisk"});
    let found = |desk: &mut Desk| {
        let found = desk.answer(&blotter, "findIntentRequest", &find);
        apps(&found["appIntent"])
    };
    let refused_as_new = |desk: &mut Desk| {
        for (target, error) in [
            (json!({"appId": "risk"}), "TargetAppUnavailable"),
            (Value::Null, "NoAppsFound"),
        ] {
            let context = instrument("AAPL");
            let new = desk.raise_saying(&blotter, Some("ViewRisk"), &context, &target, Some(true));
            assert_eq!(new.0[0].1["payload"]["error"], error, "{target}");
            assert_eq!(new.1, None);
        }
    };
    assert_eq!(found(&mut desk), ["risk"]);
    let risk = desk.connect("k1", "risk");
    assert_eq!(found(&mut desk), ["risk"], "it does not listen yet");
    refused_as_new(&mut desk);
    listen_for(&mut desk, &risk, "ViewRisk");
    assert_eq!(found(&mut desk), ["risk/k1"]);
    refused_as_new(&mut desk);
    desk.close(&risk);
    assert!(raise(&mut desk, &blotter, "ViewRisk").1.is_some());
}

#[test]
fn of_the_copies_that_the_user_started_the_one_that_listens_gets_it() {
    let (mut desk, blotter) = desk();
    desk.connect("k1", "risk");
    let listening = desk.connect("k2", "risk");
    listen_for(&mut desk, &listening, "ViewRisk");
    listen(&mut desk, &listening, &Value::Null, &json!(INSTRUMENT));
    let risk = json!({"appId": "risk"});
    let (raised, _) = desk.raise(&blotter, Some("ViewRisk"), &instrument("AAPL"), &risk);
    let expected = [("k2", "intentEvent"), ("b1", "raiseIntentResponse")];
    assert_eq!(kinds(&raised), expected);
    let (opened, _) = open(&mut desk, &blotter, "risk");
    let expected = [("b1", "openResponse"), ("k2", "broadcastEvent")];
    assert_eq!(kinds(&opened), expected);
}

#[test]
fn a_context_raised_at_a_program_that_runs_goes_as_the_intent_it_listens_for() {
    let text = json!({"platform": {"id": "d", "name": "D"}, "apps": [
        {"appId": "blotter", "title": "Blotter", "type": "web", "details": {"url": "blotter/index.html"}},
        {"appId": "risk", "title": "Risk", "type": "native", "details": {"path": "a.exe"},
            "native": {"fdc3": true, "instances": "one"},
            "interop": {"intents": {"listensFor": {
                "ViewLimits": {"contexts": [INSTRUMENT]}, "ViewRisk": {"contexts": [INSTRUMENT]}}}}},
    ]});
    let mut desk = Desk::of(&text.to_string(), &[]);
    let blotter = desk.connect("b1", "blotter");
    let risk = desk.connect("k1", "risk");
    listen_for(&mut desk, &risk, "ViewRisk");
    let (raised, launch) = desk.raise(
        &blotter,
        None,
        &instrument("AAPL"),
        &json!({"appId": "risk"}),
    );
    let event = raised.iter().find(|(to, _)| to == "k1").unwrap();
    assert_eq!(event.1["payload"]["intent"], "ViewRisk");
    assert_eq!(launch, None);
}

#[test]
fn what_waits_on_one_program_that_starts_counts_as_one_instance() {
    let (mut desk, blotter) = desk();
    for _ in 0..Limit::PendingDeliveries.max() - 1 {
        raise(&mut desk, &blotter, "ViewRisk");
    }
    let most = Limit::Instances.max();
    for n in 0..most - 3 {
        desk.connect(&format!("t{n}"), "terminal");
    }
    let last = open(&mut desk, &blotter, "terminal").1;
    assert!(
        last.is_some(),
        "the blotter, risk, the others and this are {most}"
    );
}
