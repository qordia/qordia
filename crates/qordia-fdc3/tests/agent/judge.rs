//! The desk's rules: what they refuse is not done, and what they keep from an app never reaches it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use qordia_core::{AppId, InstanceId};
use qordia_fdc3::{Ask, Given, Handler, Input, Judge, Verdict, envelope};
use serde_json::{Value, json};

use crate::support::{Desk, instrument, kinds, listen_for, request, sent};

const CHANNEL: &str = "fdc3.channel.1";

/// Rules that note each question and answer it by the app it is about.
#[derive(Default)]
struct Rules {
    /// The app that is refused whatever it asks.
    refused: &'static str,
    /// The app whose requests are held.
    held: Cell<&'static str>,
    /// The app that is given nothing from `source`.
    kept_from: &'static str,
    source: &'static str,
    asked: RefCell<Vec<String>>,
}

impl Judge for Rules {
    fn asks(&self, ask: Ask<'_>) -> Verdict {
        let to = match ask.to {
            None => String::new(),
            Some(Handler { app, intent, runs }) => {
                format!(" {intent} at {}{app}", if runs { "" } else { "a new " })
            }
        };
        let (kind, _) = envelope(ask.request);
        let asked = format!("{}/{} {kind}{to}", ask.app, ask.instance);
        self.asked.borrow_mut().push(asked);
        if ask.app == self.refused {
            Verdict::Refuse
        } else if ask.app == self.held.get() {
            Verdict::Hold
        } else {
            Verdict::Allow
        }
    }

    fn gives(&self, to: &str, given: Given<'_>) -> bool {
        let source = match given {
            Given::Context { source, .. } | Given::Result { source, .. } => source,
            Given::Opening => return to != self.kept_from,
        };
        to != self.kept_from || source != self.source
    }
}

/// A desk whose rules refuse the blotter everything.
fn refusing_the_blotter() -> (Desk, Rc<Rules>) {
    let rules = Rc::new(Rules {
        refused: "blotter",
        ..Rules::default()
    });
    let mut desk = Desk::new();
    desk.judge = rules.clone();
    (desk, rules)
}

/// A desk whose rules give the chart nothing from the blotter.
fn keeping_the_blotter_from_the_chart() -> Desk {
    let mut desk = Desk::new();
    desk.judge = Rc::new(Rules {
        kept_from: "chart",
        source: "blotter",
        ..Rules::default()
    });
    desk
}

/// What a request about the contexts of every type on the channel says.
fn every_type() -> Value {
    json!({ "channelId": CHANNEL, "contextType": null })
}

fn broadcast(desk: &mut Desk, from: &InstanceId, context: &Value) -> Vec<(String, Value)> {
    let payload = json!({ "channelId": CHANNEL, "context": context });
    desk.post(from, "broadcastRequest", &payload)
}

#[test]
fn a_refused_request_gets_fdc3s_nearest_error() {
    let (mut desk, _) = refusing_the_blotter();
    let blotter = desk.connect("b1", "blotter");
    let on_channel = json!({ "channelId": CHANNEL });
    let listener = json!({ "listenerUUID": "l1" });
    let private = json!({ "privateChannelId": CHANNEL, "listenerType": null });
    let context = instrument("AAPL");
    let at_chart = json!({ "app": { "appId": "chart" } });
    let raise = json!({ "intent": "ViewChart", "context": context });
    let result =
        json!({ "intentEventUuid": "e", "raiseIntentRequestUuid": "r", "intentResult": {} });
    let channels = [
        ("addContextListener", every_type()),
        (
            "addEventListener",
            json!({ "channelId": null, "type": null }),
        ),
        (
            "broadcast",
            json!({ "channelId": CHANNEL, "context": context }),
        ),
        ("clearContext", every_type()),
        ("contextListenerUnsubscribe", listener.clone()),
        ("createPrivateChannel", json!({})),
        ("eventListenerUnsubscribe", listener.clone()),
        ("getCurrentChannel", json!({})),
        ("getCurrentContext", every_type()),
        ("getOrCreateChannel", on_channel.clone()),
        ("getUserChannels", json!({})),
        ("joinUserChannel", on_channel.clone()),
        ("leaveCurrentChannel", json!({})),
        ("privateChannelAddEventListener", private),
        ("privateChannelDisconnect", on_channel),
        ("privateChannelUnsubscribeEventListener", listener.clone()),
    ];
    let apps = [
        ("addIntentListener", json!({ "intent": "ViewChart" })),
        ("findInstances", at_chart.clone()),
        ("findIntent", json!({ "intent": "ViewChart" })),
        ("findIntentsByContext", json!({ "context": context })),
        ("getAppMetadata", at_chart.clone()),
        ("intentListenerUnsubscribe", listener),
        ("intentResult", result),
        ("open", at_chart),
        ("raiseIntent", raise),
        ("raiseIntentForContext", json!({ "context": context })),
    ];
    for (requests, error) in [
        (&channels[..], "AccessDenied"),
        (&apps[..], "ResolverUnavailable"),
    ] {
        for (name, payload) in requests {
            let answer = desk.ask(&blotter, &format!("{name}Request"), payload);
            assert_eq!(answer["type"], format!("{name}Response"));
            assert_eq!(answer["payload"], json!({ "error": error }), "{name}");
            assert_eq!(answer["meta"]["requestUuid"], "r1");
        }
    }
}

#[test]
fn a_refused_close_leaves_the_window_open() {
    let (mut desk, _) = refusing_the_blotter();
    let blotter = desk.connect("b1", "blotter");
    let close = request("closeRequest", &json!({})).to_string();
    let outbox = desk.send(&blotter, &close).unwrap();
    assert!(outbox.closes().is_empty());
    assert_eq!(sent(&outbox), []);
}

#[test]
fn a_refused_broadcast_reaches_nobody_and_is_not_kept() {
    let (mut desk, _) = refusing_the_blotter();
    let (blotter, chart) = desk.blotter_and_chart();
    desk.ask(&chart, "addContextListenerRequest", &every_type());
    desk.agent.hold_broadcasts(true);
    assert_eq!(broadcast(&mut desk, &blotter, &instrument("AAPL")).len(), 1);
    let current = desk.answer(&chart, "getCurrentContextRequest", &every_type());
    assert_eq!(current["context"], Value::Null);
}

#[test]
fn a_raise_is_judged_once_by_where_it_goes() {
    let mut desk = Desk::new();
    let rules = Rc::new(Rules::default());
    desk.judge = rules.clone();
    let blotter = desk.connect("b1", "blotter");
    let context = instrument("AAPL");
    let chart = json!({ "appId": "chart" });
    let asked = |desk: &mut Desk, intent: Option<&str>, target: &Value| {
        rules.asked.borrow_mut().clear();
        desk.raise(&blotter, intent, &context, target);
        rules.asked.take()
    };
    let raised = |to: &str| vec![format!("blotter/b1 raiseIntentRequest{to}")];
    let analysis = Some("ViewAnalysis");
    let launches = asked(&mut desk, analysis, &Value::Null);
    assert_eq!(launches, raised(" ViewAnalysis at a new chart"));
    assert_eq!(
        asked(&mut desk, Some("ViewChart"), &Value::Null),
        raised("")
    );
    assert_eq!(asked(&mut desk, Some("Nothing"), &chart), raised(""));
    let running = desk.connect("c1", "chart");
    listen_for(&mut desk, &running, "ViewAnalysis");
    let to_chart = raised(" ViewAnalysis at chart");
    assert_eq!(asked(&mut desk, analysis, &Value::Null), to_chart);
    assert_eq!(
        asked(
            &mut desk,
            None,
            &json!({ "appId": "chart", "instanceId": "c1" })
        ),
        ["blotter/b1 raiseIntentForContextRequest ViewAnalysis at chart"]
    );
}

#[test]
fn a_refused_raise_starts_no_app_and_reaches_no_handler() {
    let (mut desk, _) = refusing_the_blotter();
    let (blotter, chart) = desk.blotter_and_chart();
    listen_for(&mut desk, &chart, "ViewAnalysis");
    for intent in [Some("ViewAnalysis"), Some("ViewChart"), None] {
        let (answers, launch) = desk.raise(&blotter, intent, &instrument("AAPL"), &Value::Null);
        assert_eq!(launch, None);
        let [(to, answer)] = answers.as_slice() else {
            panic!("only the raiser hears of it: {answers:?}");
        };
        assert_eq!(to, "b1");
        assert_eq!(answer["payload"], json!({ "error": "ResolverUnavailable" }));
    }
}

#[test]
fn a_held_request_does_nothing_until_it_is_given_again() {
    let mut desk = Desk::new();
    let rules = Rc::new(Rules::default());
    desk.judge = rules.clone();
    let (blotter, chart) = desk.blotter_and_chart();
    listen_for(&mut desk, &chart, "ViewAnalysis");
    desk.ask(&chart, "addContextListenerRequest", &every_type());
    let context = instrument("AAPL");
    let at_heatmap = json!({ "app": { "appId": "heatmap" } });
    let raise = json!({ "intent": "ViewAnalysis", "context": context });
    let share = json!({ "channelId": CHANNEL, "context": context });
    for (kind, payload, answers, launches) in [
        ("openRequest", at_heatmap, 0, 1),
        ("broadcastRequest", share, 2, 0),
        ("raiseIntentRequest", raise, 2, 0),
    ] {
        let request = request(kind, &payload).to_string();
        rules.held.set("blotter");
        let held = desk.send(&blotter, &request).unwrap();
        assert_eq!((sent(&held).len(), held.launches().len()), (0, 0), "{kind}");
        rules.held.set("");
        let given = desk.send(&blotter, &request).unwrap();
        let did = (sent(&given).len(), given.launches().len());
        assert_eq!(did, (answers, launches), "{kind}");
    }
}

#[test]
fn what_waits_behind_a_held_broadcast_is_judged_when_it_is_answered() {
    let mut desk = Desk::new();
    let rules = Rc::new(Rules::default());
    desk.judge = rules.clone();
    let blotter = desk.connect("b1", "blotter");
    desk.agent.hold_broadcasts(true);
    let held = json!({ "channelId": CHANNEL, "context": instrument("AAPL") });
    let held = request("broadcastRequest", &held).to_string();
    let outbox = desk.send(&blotter, &held).unwrap();
    let ticket = outbox.holds()[0].ticket;
    assert_eq!(desk.post(&blotter, "getInfoRequest", &json!({})), []);
    assert_eq!(rules.asked.take(), ["blotter/b1 broadcastRequest"]);
    desk.handle(Input::Release {
        ticket,
        deliver: true,
    })
    .unwrap();
    assert_eq!(rules.asked.take(), ["blotter/b1 getInfoRequest"]);
}

#[test]
fn a_context_reaches_only_the_apps_that_may_have_it() {
    let mut desk = keeping_the_blotter_from_the_chart();
    let (blotter, chart) = desk.blotter_and_chart();
    let heatmap = desk.connect("h1", "heatmap");
    let hear = json!({ "channelId": CHANNEL, "type": "CONTEXT_CLEARED" });
    for listener in [&chart, &heatmap] {
        desk.ask(listener, "addContextListenerRequest", &every_type());
        desk.ask(listener, "addEventListenerRequest", &hear);
    }
    let from_heatmap = broadcast(&mut desk, &heatmap, &instrument("MSFT"));
    let to_chart = [("c1", "broadcastEvent"), ("h1", "broadcastResponse")];
    assert_eq!(kinds(&from_heatmap), to_chart);
    let portfolio = json!({ "type": "fdc3.portfolio" });
    let from_blotter = broadcast(&mut desk, &blotter, &portfolio);
    let not_to_chart = [("h1", "broadcastEvent"), ("b1", "broadcastResponse")];
    assert_eq!(kinds(&from_blotter), not_to_chart);

    let current = |desk: &mut Desk, reader: &InstanceId, of: Value| {
        let payload = json!({ "channelId": CHANNEL, "contextType": of });
        desk.answer(reader, "getCurrentContextRequest", &payload)
    };
    let latest = current(&mut desk, &heatmap, Value::Null);
    assert_eq!(latest["context"], portfolio);
    let latest = current(&mut desk, &chart, Value::Null);
    assert_eq!(
        latest["context"],
        instrument("MSFT"),
        "the latest it may have"
    );
    let kept = current(&mut desk, &chart, json!("fdc3.portfolio"));
    assert_eq!(kept, json!({ "context": null, "metadata": null }));

    let cleared = desk.post(&blotter, "clearContextRequest", &every_type());
    let not_to_chart = [
        ("h1", "contextClearedEvent"),
        ("b1", "clearContextResponse"),
    ];
    assert_eq!(kinds(&cleared), not_to_chart);
}

#[test]
fn an_app_that_may_not_have_a_context_is_opened_only_without_one() {
    let mut desk = keeping_the_blotter_from_the_chart();
    let blotter = desk.connect("b1", "blotter");
    let mut open = json!({ "app": { "appId": "chart" }, "context": instrument("AAPL") });
    let (answers, launch) = desk.open(&blotter, &open);
    assert_eq!(launch, None);
    assert_eq!(answers[0].1["payload"]["error"], "ResolverUnavailable");
    open["context"].take();
    assert!(desk.open(&blotter, &open).1.is_some());
}

#[test]
fn a_result_the_raiser_may_not_have_is_no_result() {
    let mut desk = keeping_the_blotter_from_the_chart();
    let (blotter, chart) = desk.blotter_and_chart();
    listen_for(&mut desk, &blotter, "ViewOrders");
    let created = desk.answer(&blotter, "createPrivateChannelRequest", &json!({}));
    let private = &created["privateChannel"];
    for result in [
        json!({ "context": instrument("AAPL") }),
        json!({ "channel": private }),
    ] {
        let raised = desk.raise(
            &chart,
            Some("ViewOrders"),
            &instrument("AAPL"),
            &Value::Null,
        );
        let event = raised.0.iter().find(|(to, _)| to == "b1").unwrap();
        let given = desk.give_result(&blotter, &event.1, &result);
        let answer = given.iter().find(|(to, _)| to == "c1").unwrap();
        assert_eq!(answer.1["type"], "raiseIntentResultResponse");
        assert_eq!(answer.1["payload"], json!({ "error": "NoResultReturned" }));
    }
    let read = json!({ "channelId": private["id"], "contextType": null });
    let error = desk.error(&chart, "getCurrentContextRequest", &read);
    assert_eq!(error, "AccessDenied", "it did not join the private channel");
    assert_eq!(desk.agent.results_owed(), 0);
}

#[test]
fn the_runtime_may_keep_a_response_to_itself() {
    let mut desk = Desk::new();
    let (blotter, _) = desk.blotter_and_chart();
    let info = request("getInfoRequest", &json!({})).to_string();
    let mut outbox = desk.send(&blotter, &info).unwrap();
    outbox.keep_responses(|to, _| {
        assert_eq!(*to, blotter);
        true
    });
    assert_eq!(kinds(&sent(&outbox)).len(), 1);
    outbox.keep_responses(|_, _| false);
    assert_eq!(sent(&outbox), []);
}

#[test]
fn an_intent_for_an_app_goes_to_its_first_instance_that_listens() {
    let mut desk = Desk::new();
    let chart = AppId::parse("chart").unwrap();
    let handler = |desk: &Desk| {
        let handler = desk
            .agent
            .running_handler(&chart, "ViewChart", "fdc3.instrument");
        handler.cloned()
    };
    assert_eq!(handler(&desk), None);
    let first = desk.connect("c1", "chart");
    let second = desk.connect("c2", "chart");
    assert_eq!(handler(&desk), Some(first));
    listen_for(&mut desk, &second, "ViewChart");
    assert_eq!(handler(&desk), Some(second));
}
