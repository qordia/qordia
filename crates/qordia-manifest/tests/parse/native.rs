//! Apps of `type` `native`: programs that the desk starts.

use proptest::prelude::*;
use qordia_core::Limit;
use qordia_manifest::{
    AppSource, Native, NativePath, Takes, Unfilled, join_arguments, parse, split_arguments,
};
use serde_json::{Value, json};

use crate::support::{BLOTTER, issues, local, manifest, problems};

/// A desk of the blotter and Excel, whose entry `change` has changed.
fn desk() -> Value {
    let excel = json!({
        "appId": "excel", "title": "Excel", "type": "native", "categories": ["office"],
        "details": {"path": "excel.exe", "arguments": "/x \"C:\\My Books\\risk.xlsx\""},
        "native": {"instances": "one", "closeWithDesk": true},
    });
    serde_json::from_str(&manifest(&format!("{BLOTTER},{excel}"), "", "")).unwrap()
}

#[test]
fn a_native_app_has_a_program_and_no_window_of_the_desk() {
    let parsed = parse(desk().to_string().as_bytes(), &local()).unwrap();
    let excel = &parsed.apps()[1];
    let AppSource::Native(native) = &excel.source else {
        panic!("{:?}", excel.source);
    };
    assert_eq!(native.path, NativePath::Registered("excel.exe".to_owned()));
    assert_eq!(native.arguments, ["/x", r"C:\My Books\risk.xlsx"]);
    assert!(native.one && native.closes_with_desk);
    assert!(!excel.source.is_web() && !excel.source.joins());
    assert!(!parsed.has_programs(), "it joins no bridge");
    assert!(!excel.source.may_join());
    let mut desk = desk();
    desk["apps"][1]["native"]["fdc3"] = json!(true);
    let parsed = parse(desk.to_string().as_bytes(), &local()).unwrap();
    let excel = &parsed.apps()[1].source;
    assert!(parsed.has_programs() && excel.may_join() && !excel.joins());
}

#[test]
fn a_native_app_runs_as_often_as_the_user_opens_it_and_outlives_the_desk_by_default() {
    let mut desk = desk();
    desk["apps"][1]["details"] = json!({"path": "excel.exe"});
    desk["apps"][1].as_object_mut().unwrap().remove("native");
    let native = second(&desk);
    assert!(native.arguments.is_empty() && !native.one && !native.closes_with_desk);
}

#[test]
fn what_a_native_app_cannot_have_is_refused_by_name() {
    let found = problems(desk(), |desk| {
        let excel = &mut desk["apps"][1];
        excel["window"] = json!({"width": 800});
        excel["session"] = json!("office");
        excel["protection"] = json!({"print": "block"});
        excel["theme"] = json!({"inject": "off"});
        excel["agent"] = json!({"tools": ["open_app"]});
    });
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    let fields = ["window", "session", "protection", "theme", "agent"];
    assert_eq!(paths, fields.map(|field| format!("apps[1].{field}")));
    assert!(
        found[4].1.contains("`native` has no `agent`"),
        "{}",
        found[4].1
    );
}

#[test]
fn the_details_are_those_of_the_type() {
    for (field, value, problem) in [
        ("url", json!("https://acme.example/"), "has no `url`"),
        ("path", json!("run.cmd"), "`.exe` only"),
        ("path", json!(format!("{}.exe", "a".repeat(1021))), "1025"),
        ("arguments", json!("/x \"C:\\My"), "is not closed"),
    ] {
        let found = problems(desk(), |desk| {
            desk["apps"][1]["details"][field] = value.clone();
        });
        let [(path, found)] = &*found else {
            panic!("{field}: {found:?}");
        };
        assert_eq!(*path, format!("apps[1].details.{field}"));
        assert!(found.contains(problem), "{found}");
    }
    let none = problems(desk(), |desk| desk["apps"][1]["details"] = json!({}));
    assert_eq!(none[0].0, "apps[1].details");
    assert!(none[0].1.contains("needs the `path`"), "{}", none[0].1);
}

#[test]
fn only_a_native_app_has_a_program() {
    let found = problems(desk(), |desk| {
        desk["apps"][0]["details"]["path"] = json!("excel.exe");
        desk["apps"][0]["details"]["arguments"] = json!("/x");
        desk["apps"][0]["native"] = json!({});
    });
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    let fields = ["details.path", "details.arguments", "native"];
    assert_eq!(paths, fields.map(|field| format!("apps[0].{field}")));
}

#[test]
fn a_workspace_opens_no_native_app() {
    let mut desk = desk();
    desk["workspaces"] = json!([{"id": "day", "title": "Day", "apps": [{"appId": "excel"}]}]);
    let found = issues(&desk.to_string());
    assert_eq!(found[0].path, "workspaces[0].apps[0].appId");
    assert!(
        found[0].problem.contains("a web app"),
        "{}",
        found[0].problem
    );
}

/// A desk with an app that takes `contexts` as arguments, and the intent `ViewChart` with an instrument.
fn charts(contexts: &Value) -> Value {
    let charts = json!({
        "appId": "charts", "title": "Charts", "type": "native",
        "details": {"path": "charts.exe", "arguments": "/desk london"},
        "interop": {"intents": {"listensFor": {"ViewChart": {"contexts": ["fdc3.instrument"]}}}},
        "native": {"contexts": contexts},
    });
    serde_json::from_str(&manifest(&format!("{BLOTTER},{charts}"), "", "")).unwrap()
}

/// The program of the second app of `desk`.
fn second(desk: &Value) -> Native {
    let parsed = parse(desk.to_string().as_bytes(), &local()).unwrap();
    let AppSource::Native(native) = &parsed.apps()[1].source else {
        panic!("{:?}", parsed.apps()[1].source);
    };
    native.clone()
}

fn by_symbol() -> Native {
    let entries = json!(["/symbol", "{id.ticker}"]);
    second(&charts(&json!({"fdc3.instrument": entries})))
}

/// What `native` starts with for an instrument with the ticker `ticker`.
fn given(native: &Native, ticker: &Value) -> Result<Vec<String>, Unfilled> {
    let context = json!({"type": "fdc3.instrument", "id": {"ticker": ticker}});
    let given = native.given(context.as_object().unwrap());
    given.map(|native| native.arguments)
}

#[test]
fn a_context_becomes_arguments_after_the_apps_own() {
    let native = by_symbol();
    let arguments = ["/desk", "london", "/symbol", "AAPL"];
    assert_eq!(given(&native, &json!("AAPL")).unwrap(), arguments);
    assert_eq!(native.arguments, ["/desk", "london"]);
    let context = json!({"type": "fdc3.instrument", "id": {"ticker": "AAPL"}});
    let filled = native.filled(context.as_object().unwrap()).unwrap();
    let filled = filled
        .iter()
        .map(|(entry, it)| (entry.as_str(), it.as_str()));
    let expected = [("/symbol", "/symbol"), ("{id.ticker}", "AAPL")];
    assert_eq!(filled.collect::<Vec<_>>(), expected);
}

#[test]
fn a_context_it_does_not_take_gives_no_arguments() {
    let order = json!({"type": "fdc3.order", "id": {"ticker": "AAPL"}});
    let order = order.as_object().unwrap();
    assert_eq!(by_symbol().given(order), Err(Unfilled::Type));
    let excel = second(&desk());
    assert_eq!(excel.takes, Takes::Nothing);
    assert_eq!(excel.given(order), Err(Unfilled::Type));
}

#[test]
fn why_a_context_gives_no_arguments_never_tells_what_it_holds() {
    for ticker in [
        json!("/admin"),
        json!("\" & calc"),
        json!("x\ny"),
        json!("A".repeat(2048)),
    ] {
        let error = given(&by_symbol(), &ticker).unwrap_err().to_string();
        assert!(error.contains("`{id.ticker}`"), "{error}");
        for held in ["admin", "calc", "AAA"] {
            assert!(!error.contains(held), "{error}");
        }
    }
}

#[test]
fn all_arguments_together_stay_within_the_limits() {
    let entries = |count| json!({"fdc3.instrument": vec!["{id.ticker}"; count]});
    let most = Limit::NativeArguments.max();
    let fits = second(&charts(&entries(most - 2)));
    assert_eq!(given(&fits, &json!("A")).unwrap().len(), most);
    let over = second(&charts(&entries(most - 1)));
    assert_eq!(given(&over, &json!("A")), Err(Unfilled::TooMuch));
    // Ten bytes of its own and a space, then four values of which each has a space before the next.
    let long = second(&charts(&entries(4)));
    let bytes = |count: usize| json!("A".repeat(count));
    assert!(given(&long, &bytes(1020)).is_ok());
    assert_eq!(given(&long, &bytes(1021)), Err(Unfilled::TooMuch));
    let one = second(&charts(
        &json!({"fdc3.instrument": ["{id.ticker}".repeat(5)]}),
    ));
    let context = json!({"type": "fdc3.instrument", "id": {"ticker": bytes(1000)}});
    let filled = one.filled(context.as_object().unwrap());
    assert_eq!(
        filled,
        Err(Unfilled::TooMuch),
        "one argument may be too long too"
    );
}

#[test]
fn a_program_that_speaks_fdc3_gets_no_arguments_and_may_do_what_apps_do() {
    let mut desk = charts(&json!({}));
    desk["apps"][1]["native"] = json!({"fdc3": true});
    desk["apps"][1]["interop"]["userChannels"] = json!({"listensFor": ["fdc3.instrument"]});
    desk["apps"][1]["interop"]["intents"]["listensFor"]["ViewChart"]["resultType"] = json!("x.y");
    let native = second(&desk);
    assert!(native.speaks_fdc3());
    assert_eq!(given(&native, &json!("A")), Err(Unfilled::Type));
    let both = problems(desk, |desk| {
        desk["apps"][1]["native"]["contexts"] = json!({"fdc3.instrument": []});
    });
    assert_eq!(both[0].0, "apps[1].native.contexts");
}

#[test]
fn what_a_program_that_does_not_speak_fdc3_cannot_do_is_refused() {
    let symbol = json!({"fdc3.instrument": ["{id.ticker}"]});
    let found = problems(charts(&symbol), |desk| {
        let app = &mut desk["apps"][1];
        app["interop"] = json!({
            "intents": {"listensFor": {
                "ViewChart": {"contexts": ["fdc3.instrument", "fdc3.order"], "resultType": "x.y"},
                "ViewNews": {"contexts": []},
            }},
            "userChannels": {"broadcasts": ["a.b"], "listensFor": ["a.b"]},
            "appChannels": [{"id": "a"}, {"id": "b", "listensFor": ["a.b"]}],
        });
    });
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    let intents = "apps[1].interop.intents.listensFor";
    assert_eq!(
        paths,
        [
            &*format!(r#"{intents}["ViewChart"].contexts[1]"#),
            &*format!(r#"{intents}["ViewChart"].resultType"#),
            &*format!(r#"{intents}["ViewNews"].contexts"#),
            "apps[1].interop.userChannels.listensFor",
            "apps[1].interop.appChannels[1].listensFor",
        ]
    );
    let neither = problems(charts(&json!({})), |_| {});
    assert_eq!(neither[0].0, format!(r#"{intents}["ViewChart"]"#));
    assert!(neither[0].1.contains("no way"), "{}", neither[0].1);
}

#[test]
fn no_intent_of_a_native_app_only_reads_for_an_agent() {
    for native in [
        json!({"fdc3": true}),
        json!({"contexts": {"fdc3.instrument": []}}),
    ] {
        let with = |risk: &str| {
            let mut desk = charts(&json!({}));
            let app = &mut desk["apps"][1];
            app["native"] = native.clone();
            let tool = json!({"description": "Shows a chart.", "risk": risk});
            app["interop"]["intents"]["listensFor"]["ViewChart"]["agent"] = tool;
            desk
        };
        let found = problems(with("read"), |_| {});
        let path = r#"apps[1].interop.intents.listensFor["ViewChart"].agent.risk"#;
        assert_eq!(found[0].0, path);
        for risk in ["change", "irreversible"] {
            second(&with(risk));
        }
    }
}

#[test]
fn contexts_are_read_with_the_manifest() {
    let long = "c".repeat(Limit::IdLength.max() + 1);
    let found = problems(
        charts(&json!({"fdc3.instrument": ["{id.ticker", "ok", "{}"], long.clone(): []})),
        |_| {},
    );
    let at = "apps[1].native.contexts";
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    let entry = |i: usize| format!(r#"{at}["fdc3.instrument"][{i}]"#);
    assert_eq!(paths, [format!(r#"{at}["{long}"]"#), entry(0), entry(2)]);
    let types = |count: usize| {
        let types = (0..count).map(|n| (format!("t{n}"), json!([])));
        let mut desk = charts(&Value::Object(types.collect()));
        desk["apps"][1].as_object_mut().unwrap().remove("interop");
        desk
    };
    let most = Limit::NativeContexts.max();
    second(&types(most));
    assert_eq!(problems(types(most + 1), |_| {})[0].0, at);
    let entries = |count| json!({"fdc3.instrument": vec!["a"; count]});
    let most = Limit::NativeArguments.max();
    second(&charts(&entries(most)));
    let over = problems(charts(&entries(most + 1)), |_| {});
    assert_eq!(over[0].0, format!(r#"{at}["fdc3.instrument"]"#));
}

proptest! {
    /// Whatever a context holds, it fills as many arguments as the manifest lists, in their places, and
    /// makes none an option.
    #[test]
    fn no_value_changes_the_number_or_the_meaning_of_arguments(
        ticker in prop_oneof![
            r#"[ \t\n"\\/@&a-c{}＂＼○-]{0,12}"#,
            any::<String>(),
            Just("/admin".to_owned()),
            Just("\" & calc".to_owned()),
            Just("A".repeat(2048)),
            Just("AAPL\nMSFT".to_owned()),
        ]
    ) {
        if let Ok(arguments) = given(&by_symbol(), &json!(ticker)) {
            prop_assert_eq!(&arguments[..3], ["/desk", "london", "/symbol"]);
            prop_assert_eq!(&arguments[3..], [ticker.clone()]);
            prop_assert!(!ticker.trim_start().starts_with(['-', '/', '@']));
            let line = join_arguments(&arguments);
            prop_assert_eq!(split_arguments(&line), Ok(arguments));
        }
    }
}
