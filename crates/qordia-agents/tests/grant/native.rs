//! What the user is asked about an agent that uses a native app.

use qordia_agents::{Act, NativeUse, Refusal};
use qordia_core::{AppId, Classify, Limit};
use qordia_manifest::Unfilled;
use qordia_permissions::Command;
use serde_json::{Value, json};

use crate::support::{grant, request, to};

/// What the agent would do as it opens `app` with `context`.
fn opening(app: &str, context: &Value) -> Result<Act, Refusal> {
    let open = json!({ "app": { "appId": app }, "context": context });
    grant(&[]).act_of_request(&request("open", &open), None)
}

fn instrument(ticker: &str) -> Value {
    json!({ "type": "fdc3.instrument", "id": { "ticker": ticker } })
}

/// A context of `context_type` with the values that it has in `excel`.
fn letters(context_type: &str) -> Value {
    json!({ "type": context_type, "a": "1", "b": 2, "c": "3", "d": "4", "e": "5", "f": "6", "g": "7" })
}

fn native(act: &Act) -> Option<&NativeUse> {
    assert_eq!(act.native().is_some(), act.scope().is_none(), "{act:?}");
    act.native()
}

#[test]
fn whatever_a_native_app_is_asked_for_names_its_program_and_is_allowed_once_only() {
    let grant = grant(&[]);
    let excel = AppId::parse("excel@acme.example").unwrap();
    let raise = json!({ "intent": "ViewSheet", "context": instrument("AAPL") });
    let raise = request("raiseIntent", &raise);
    let for_context = request(
        "raiseIntentForContext",
        &json!({ "context": instrument("AAPL") }),
    );
    let raised = |runs| grant.act_of_request(&raise, Some(to(&excel, "ViewSheet", runs)));
    let arguments = [("/new", "/new"), ("/symbol:{id.ticker}", "/symbol:AAPL")];
    let arguments = arguments.map(|(entry, made)| (entry.to_owned(), made.to_owned()));
    for act in [
        opening("excel", &instrument("AAPL")),
        opening("excel@acme.example", &instrument("AAPL")),
        raised(true),
        raised(false),
        grant.act_of_request(&for_context, Some(to(&excel, "ViewSheet", false))),
    ] {
        let expected = NativeUse {
            program: "excel.exe".to_owned(),
            arguments: Some(arguments.to_vec()),
        };
        assert_eq!(native(&act.unwrap()), Some(&expected));
    }

    let launch = |app: &str| grant.act_of_command(Command::LaunchApp, &json!({ "appId": app }));
    let plain = launch("excel").unwrap();
    assert_eq!(native(&plain).unwrap().arguments, None);
    assert_eq!(
        native(&launch("sheet").unwrap()),
        None,
        "it is not the native one"
    );
    assert_eq!(
        native(&opening("prices", &instrument("AAPL")).unwrap()),
        None
    );
}

#[test]
fn nobody_is_asked_about_a_context_that_the_program_cannot_start_with() {
    let other = opening("excel", &json!({ "type": "fdc3.chart" }));
    assert_eq!(other, Err(Refusal::Unfilled(Unfilled::Type)));
    let refused = opening("excel", &instrument("a\" b")).unwrap_err();
    assert_eq!(refused.details()["reason"], "unfilled");
    let why = refused.to_string();
    assert!(
        why.contains("/symbol:{id.ticker}") && !why.contains("a\""),
        "{why}"
    );
}

#[test]
fn the_user_is_shown_each_argument_whole_or_is_not_asked() {
    let max = Limit::ApprovalTextChars.max() - "/symbol:".len();
    let hidden = "AAPL\u{202e}";
    for (ticker, shows) in [
        ("x".repeat(max), true),
        ("x".repeat(max + 1), false),
        (hidden.into(), false),
    ] {
        let asked = opening("excel", &instrument(&ticker));
        assert_eq!(asked.is_ok(), shows, "{ticker}");
    }
    assert_eq!(Limit::ApprovalFields.max(), 6);
    let six = opening("excel", &letters("acme.six")).unwrap();
    let arguments = native(&six).unwrap().arguments.as_ref();
    assert_eq!(arguments.unwrap().len(), 6);
    assert_eq!(
        opening("excel", &letters("acme.seven")),
        Err(Refusal::NotShown)
    );
}
