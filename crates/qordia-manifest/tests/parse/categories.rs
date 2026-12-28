//! The categories a desk describes, the icons it gives, and its apps by category.

use std::collections::BTreeSet;

use proptest::prelude::*;
use qordia_manifest::{Manifest, parse};
use serde_json::{Value, json};

use crate::support::{local, problems};

/// A desk with an app for each of `apps`, in those categories, that describes `categories`.
fn desk(apps: &[&[&str]], categories: &Value) -> Value {
    let apps = apps.iter().enumerate().map(|(i, categories)| {
        json!({"appId": format!("app-{i}"), "title": "App", "type": "web",
            "details": {"url": "https://apps.acme.example/"}, "categories": categories})
    });
    json!({"platform": {"id": "acme", "name": "Acme"}, "apps": apps.collect::<Vec<_>>(),
        "categories": categories})
}

fn parsed(desk: &Value) -> Manifest {
    parse(desk.to_string().as_bytes(), &local()).unwrap()
}

/// The title of each category of all apps of `manifest`, and the ids of its apps.
fn grouped(manifest: &Manifest) -> Vec<(String, Vec<&str>)> {
    let groups = manifest.by_category(manifest.apps().iter()).into_iter();
    let each = groups.map(|(category, apps)| {
        let ids = apps.iter().map(|app| app.id.as_str());
        (category.title, ids.collect())
    });
    each.collect()
}

#[test]
fn a_desk_orders_and_names_its_categories_and_the_rest_follow() {
    let apps: [&[&str]; 4] = [
        &["charts", "Market Data"],
        &["orders", " Orders "],
        &[],
        &["market data", "éclair"],
    ];
    let named = json!([
        {"name": " MARKET data ", "title": "Markets", "icon": "icons/markets.svg"},
        {"name": "news", "title": "News"},
        {"name": "orders"}
    ]);
    let manifest = parsed(&desk(&apps, &named));
    let expected = [
        ("Markets", vec!["app-0", "app-3"]),
        ("Orders", vec!["app-1"]),
        ("Charts", vec!["app-0"]),
        ("Éclair", vec!["app-3"]),
    ];
    let expected = expected.map(|(title, apps)| (title.to_owned(), apps));
    assert_eq!(grouped(&manifest), expected, "none for the news");
    let [markets, news, orders] = manifest.categories() else {
        panic!("{:?}", manifest.categories());
    };
    let icon = markets.icon.as_ref().unwrap();
    assert_eq!(icon.as_str(), "file:///C:/desk/icons/markets.svg");
    assert_eq!(markets.key, "market data");
    assert_eq!((&news.icon, orders.title.as_str()), (&None, "Orders"));

    let only = manifest
        .apps()
        .iter()
        .filter(|app| app.id.as_str() == "app-1");
    let titles = manifest.by_category(only).into_iter();
    let titles: Vec<String> = titles.map(|(category, _)| category.title).collect();
    assert_eq!(titles, ["Orders"], "of the apps that it is asked about");
}

#[test]
fn categories_and_icons_are_checked() {
    let named = json!([
        {"name": "orders"}, {"name": " Orders"}, {"name": " "}, {"name": "news", "title": ""},
        {"name": "charts", "icon": "charts.gif"}, {"name": "risk", "icon": "../risk.svg"}
    ]);
    let mut desk = desk(&[], &named);
    desk["modules"] = json!([{"source": "@qordia/launcher", "icons": {
        "qordia.launcher.dock": "search.txt", "qordia.launcher.more": "https://acme.example/more.PNG"}}]);
    let found = problems(desk, |_| {});
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|(at, what)| (at.as_str(), what.as_str()))
        .collect();
    let not_image = "is not an SVG, PNG, WebP or ICO image";
    let expected = [
        ("categories[1].name", "` Orders` is already listed"),
        ("categories[2].name", "it is empty"),
        ("categories[3].title", "it is empty"),
        ("categories[4].icon", not_image),
        ("categories[5].icon", "is outside the manifest's folder"),
        (r#"modules[0].icons["qordia.launcher.dock"]"#, not_image),
    ];
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for ((at, what), (path, problem)) in found.into_iter().zip(expected) {
        assert_eq!(at, path);
        assert!(what.ends_with(problem), "{what}");
    }
}

proptest! {
    /// Each app is once in each of its categories and in no other, however they are written.
    #[test]
    fn every_app_is_in_its_own_categories(
        apps in prop::collection::vec(prop::collection::vec("[ ]?[abAB]{1,2}[ ]?", 0..4), 0..6),
        listed in prop::collection::btree_set("[ab]{1,2}", 0..4),
    ) {
        let key = |name: &str| name.trim().to_lowercase();
        let each: Vec<Vec<&str>> = apps.iter().map(|its| its.iter().map(String::as_str).collect()).collect();
        let each: Vec<&[&str]> = each.iter().map(Vec::as_slice).collect();
        let named: Vec<Value> = listed.iter().map(|name| json!({ "name": name })).collect();
        let manifest = parsed(&desk(&each, &json!(named)));
        let groups = manifest.by_category(manifest.apps().iter());
        let mut seen = BTreeSet::new();
        for (category, its) in &groups {
            prop_assert!(!its.is_empty());
            prop_assert!(seen.insert(category.key.clone()));
            let expected = manifest.apps().iter().zip(&apps);
            let expected = expected.filter(|(_, names)| names.iter().any(|name| key(name) == category.key));
            let expected: Vec<&str> = expected.map(|(app, _)| app.id.as_str()).collect();
            let its: Vec<&str> = its.iter().map(|app| app.id.as_str()).collect();
            prop_assert_eq!(its, expected);
        }
        let all: BTreeSet<String> = apps.iter().flatten().map(|name| key(name)).collect();
        prop_assert_eq!(seen, all);
    }
}
