//! The icons of the dock: a module's own, those the desk gives in their place, and those of the
//! desk's categories.

use std::fs;
use std::path::Path;

use qordia_permissions::Command;
use qordia_runtime::load_category_icons;
use qordia_types::ErrorCode;
use serde_json::{Value, json};

use crate::choosing::{desk_with_modules, start, started, window};
use crate::commands::{audit, dock};
use crate::loading::{desk_in, load_desk, unmanaged, write_manifest};
use crate::support::{fixture_with, no_fetch, now};

/// `<svg/>` and `<svg />` as `data:` URLs.
const OWN: &str = "data:image/svg+xml;base64,PHN2Zy8+";
const DESKS: &str = "data:image/svg+xml;base64,PHN2ZyAvPg==";

/// The icon of the audit log's dock item, once a desk in `root/desk` that gives the module `icons`
/// loads it from `modules/audit` there.
fn loaded_icon(root: &Path, icons: &Value) -> Option<String> {
    let modules = json!([{"source": "./modules/audit", "icons": icons}]);
    let (registry, left_out) = load_desk(root, &modules, &no_fetch(), false, &unmanaged());
    assert!(left_out.is_empty(), "{left_out:?}");
    registry.icon("acme.audit.dock").map(ToString::to_string)
}

#[test]
fn a_dock_icon_in_the_module_folder_is_read_into_a_data_url() {
    let root = tempfile::tempdir().unwrap();
    write_manifest(root.path(), "desk/modules/audit", &audit());
    let icon = root.path().join("desk/modules/audit/icon.svg");
    fs::write(&icon, "<svg/>").unwrap();
    let none = json!({});
    assert_eq!(loaded_icon(root.path(), &none).as_deref(), Some(OWN));

    fs::write(&icon, vec![b'x'; 64 * 1024 + 1]).unwrap();
    let large = loaded_icon(root.path(), &none);
    assert_eq!(large, None, "a large icon is left out");
    fs::remove_file(&icon).unwrap();
    let missing = loaded_icon(root.path(), &none);
    assert_eq!(missing, None, "a missing icon is left out");
}

#[test]
fn the_desks_icon_goes_before_the_modules_own() {
    let root = tempfile::tempdir().unwrap();
    write_manifest(root.path(), "desk/modules/audit", &audit());
    let own = root.path().join("desk/modules/audit/icon.svg");
    fs::write(&own, "<svg/>").unwrap();
    let icons = json!({"acme.audit.dock": "icons/audit.svg"});
    let without = loaded_icon(root.path(), &icons);
    assert_eq!(without.as_deref(), Some(OWN), "the desk's is not there");

    fs::create_dir(root.path().join("desk/icons")).unwrap();
    fs::write(root.path().join("desk/icons/audit.svg"), "<svg />").unwrap();
    assert_eq!(loaded_icon(root.path(), &icons).as_deref(), Some(DESKS));
    let mut plain = audit();
    plain["contributes"]["dockItems"][0]["icon"] = Value::Null;
    write_manifest(root.path(), "desk/modules/audit", &plain);
    let only = loaded_icon(root.path(), &icons);
    assert_eq!(only.as_deref(), Some(DESKS), "for an item with none too");
}

#[test]
fn a_dock_lists_the_desks_categories_with_their_icons() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("desk")).unwrap();
    fs::write(root.path().join("desk/orders.svg"), "<svg />").unwrap();
    let categories = json!([
        {"name": "Orders", "title": "Trading", "icon": "orders.svg"},
        {"name": "charts", "icon": "charts.svg"}
    ]);
    let desk = desk_in(root.path(), "categories", &categories);
    let icons = now(load_category_icons(&desk, &no_fetch()));
    let keys: Vec<&str> = icons.keys().map(String::as_str).collect();
    assert_eq!(keys, ["orders"], "one that is not there is left out");

    let manifest = fixture_with(|manifest| {
        manifest["categories"] = categories.clone();
        manifest["apps"][0]["categories"] = json!(["charts"]);
        manifest["apps"][1]["categories"] = json!(["orders", "charts"]);
    });
    let mut may_launch = dock();
    may_launch["permissions"] = json!(["apps.launch"]);
    let mut desk = desk_with_modules(manifest, &[may_launch]);
    desk.runtime = desk.runtime.with_category_icons(icons);
    let (desk, opened) = start(desk);
    let dock = window(&opened, "acme.dock");
    let listed = desk.call_module(&dock, Command::ListCategories, &json!({}));
    let expected = json!([
        {"title": "Trading", "icon": DESKS, "apps": ["chart"]},
        {"title": "Charts", "apps": ["blotter", "chart"]}
    ]);
    assert_eq!(listed.ok(), expected);
}

#[test]
fn the_categories_are_for_who_may_list_the_apps() {
    let (desk, opened) = started(&[dock()]);
    let dock = window(&opened, "acme.dock");
    let refused = desk.call_module(&dock, Command::ListCategories, &json!({}));
    assert_eq!(refused.error().0, ErrorCode::PermissionDenied);
}
