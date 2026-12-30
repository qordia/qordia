//! Windows that open at a route of their app.

use core::time::Duration;

use qordia_core::{ErrorCode, InstanceId};
use qordia_permissions::Command;
use qordia_windows::fakes::Request;
use qordia_windows::{Content, PageFailure};
use serde_json::json;
use url::Url;

use crate::layouts::{SAVED, open, opened};
use crate::recovering::fail;
use crate::support::{Answered, Desk, desk_for, fixture_with};

/// A desk whose dock may open windows, with its dock and the chart.
fn desk() -> (Desk, [InstanceId; 2]) {
    let manifest = fixture_with(|manifest| {
        manifest["platform"]["startWorkspace"] = json!(null);
        manifest["apps"][3]["permissions"] = json!(["apps.launch", "windows.manage"]);
    });
    let desk = desk_for(manifest, <_>::default());
    desk.runtime.start();
    desk.serve();
    let windows = ["dock", "chart"].map(|id| open(&desk, id));
    (desk, windows)
}

fn open_at(desk: &Desk, by: &InstanceId, app: &str, route: &str) -> Answered {
    let args = json!({ "appId": app, "route": route });
    desk.call(by, Command::LaunchApp, &args)
}

fn chart_at(route: &str) -> Content {
    let app = Url::parse("https://charts.example/").unwrap();
    Content::Remote(app.join(route).unwrap())
}

/// What the windows that `requests` open show, less the dock.
fn shown(requests: &[Request]) -> Vec<Content> {
    let specs = opened(requests).into_iter();
    let apps = specs.filter(|spec| spec.app.as_str() != "dock");
    apps.map(|spec| spec.content.clone()).collect()
}

#[test]
fn a_window_opens_at_a_route_of_its_app() {
    let (desk, [dock, chart]) = desk();
    let answer = open_at(&desk, &chart, "chart", "/orders?side=buy");
    assert_eq!(shown(&desk.serve()), [chart_at("/orders?side=buy")]);
    assert_eq!(answer.ok()["appId"], "chart");

    open_at(&desk, &dock, "blotter", "#/orders");
    let path = "/index.html#/orders".to_owned();
    assert_eq!(shown(&desk.serve()), [Content::Bundle { path }]);
}

#[test]
fn no_app_opens_a_route_that_is_not_its_own() {
    let (desk, [dock, chart]) = desk();
    let denied = open_at(&desk, &chart, "blotter", "#/orders").error();
    assert_eq!(denied.0, ErrorCode::PermissionDenied);
    for (app, route) in [("chart", "//evil.example/"), ("blotter", "/orders")] {
        let refused = open_at(&desk, &dock, app, route).error();
        assert_eq!(refused.0, ErrorCode::InvalidInput, "{app} {route}");
    }
    assert_eq!(desk.host.take(), []);
    let open = desk.call(&dock, Command::ListWindows, &json!({})).ok();
    assert_eq!(open.as_array().unwrap().len(), 2);
}

#[test]
fn a_window_comes_back_at_its_route() {
    let (desk, [_, chart]) = desk();
    for route in ["/orders", "/trades"] {
        open_at(&desk, &chart, "chart", route);
    }
    let requests = desk.serve();
    let orders = opened(&requests)[0].instance.clone();
    fail(&desk, &orders, PageFailure::BrowserEnded);
    desk.wait(Duration::from_secs(1));
    let requests = desk.serve();
    let [Request::Rebuild(spec, None)] = &requests[..] else {
        panic!("one window made again: {requests:?}")
    };
    assert_eq!(spec.content, chart_at("/orders"));

    desk.runtime.quit();
    desk.wait(SAVED);
    let requests = desk.again().serve();
    let contents = ["", "/orders", "/trades"].map(chart_at);
    assert_eq!(shown(&requests), contents);

    // The app has moved into the desk's folder since.
    let moved = fixture_with(|manifest| {
        manifest["apps"][1]["details"]["url"] = json!("chart/index.html");
    });
    let desk = desk_for(moved, desk.store.clone());
    desk.runtime.start();
    let requests = desk.serve();
    let path = "/index.html".to_owned();
    assert_eq!(shown(&requests), vec![Content::Bundle { path }; 3]);
}
