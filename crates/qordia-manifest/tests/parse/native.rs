//! Apps of `type` `native`: programs that the desk starts.

use qordia_manifest::{AppSource, NativePath, parse};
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
}

#[test]
fn a_native_app_runs_as_often_as_the_user_opens_it_and_outlives_the_desk_by_default() {
    let mut desk = desk();
    desk["apps"][1]["details"] = json!({"path": "excel.exe"});
    desk["apps"][1].as_object_mut().unwrap().remove("native");
    let parsed = parse(desk.to_string().as_bytes(), &local()).unwrap();
    let AppSource::Native(native) = &parsed.apps()[1].source else {
        panic!("{:?}", parsed.apps()[1].source);
    };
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
