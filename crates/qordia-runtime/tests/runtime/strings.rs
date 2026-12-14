//! The strings a desk loads as it starts, from its string packages, and what each module's page
//! gets of them in the locale the user picks.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use qordia_audit::fakes::RecordedAudit;
use qordia_core::{ErrorCode, InstanceId};
use qordia_manifest::{Integrity, parse_team};
use qordia_permissions::Command;
use qordia_policy::Policies;
use qordia_runtime::{Team, forget_unpinned, load_strings, settle};
use qordia_strings::{Locale, Strings, StringsPackage};
use qordia_types::audit_event_v1::AuditType;
use qordia_windows::fakes::Request;
use serde_json::{Value, json};

use crate::choosing::{by_app, listen, registry_of, resolver, signed_in_with, start, window};
use crate::desk_settings::{set_any, settings_page};
use crate::loading::{VERSION, desk_in, fixture_manifest, machine_policy, unmanaged};
use crate::pinning::{PackageLoad, cache, kept, served_from};
use crate::settings::toasts;
use crate::signing::{sign_in, sign_out};
use crate::support::{CannedFetch, Desk, desk_with, no_fetch, now, open_asked};
use crate::teams::everyones;
use qordia_modules::fakes::packed;

const TARBALL: &str = "https://strings.acme.example/fr/-/fr-1.0.0.tgz";

/// The manifest of the string package `id`, made for runtimes `engine`.
fn package_manifest(id: &str, engine: &str) -> String {
    json!({"id": id, "version": "1.0.0", "engine": engine, "name": "Acme", "strings": "strings"})
        .to_string()
}

/// Writes the string package `id`, made for runtimes `engine`, with `files` by path, into `folder`.
fn write_package(folder: &Path, id: &str, engine: &str, files: &[(&str, &str)]) {
    let manifest = package_manifest(id, engine);
    for (path, text) in [("qordia-strings.json", manifest.as_str())]
        .iter()
        .chain(files)
    {
        let at = folder.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }
}

/// What the desk in `root/desk` that lists `strings` loads through `fetch` under `policies`, and
/// what its auditor recorded.
fn load(
    root: &Path,
    strings: &Value,
    fetch: &CannedFetch,
    policies: &Policies,
) -> (Vec<Result<StringsPackage, String>>, Arc<RecordedAudit>) {
    let (manifest, version) = (desk_in(root, "strings", strings), VERSION);
    let with = PackageLoad::new(root);
    let (folders, oversight) = (with.folders(), with.oversight(policies));
    let loading = load_strings(
        &manifest,
        &version,
        fetch,
        folders,
        oversight,
        &with.secrets,
    );
    (now(loading), with.sink)
}

/// The desk's French and German strings for `acme.toasts`, and one for another module.
fn translated(root: &Path) -> Vec<Result<StringsPackage, String>> {
    let french = r#"{"acme.toasts.title": "Notifications", "acme.other.title": "Autre"}"#;
    let german = r#"{"acme.toasts.title": "Mitteilungen"}"#;
    let files = [("strings/fr.json", french), ("strings/de.json", german)];
    write_package(&root.join("desk/strings/acme"), "acme.strings", "*", &files);
    load(
        root,
        &json!([{"source": "./strings/acme"}]),
        &no_fetch(),
        &unmanaged(),
    )
    .0
}

fn strings_of(desk: &Desk, from: &InstanceId) -> Value {
    desk.call_module(from, Command::GetStrings, &json!({})).ok()
}

#[test]
fn string_packages_load_in_order_and_one_that_holds_code_or_needs_another_runtime_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let folder = |name: &str| root.path().join("desk/strings").join(name);
    let french = [(
        "strings/fr.json",
        r#"{"acme.toasts.title": "Notifications"}"#,
    )];
    write_package(&folder("fr"), "acme.strings-fr", "*", &french);
    write_package(
        &folder("code"),
        "acme.code",
        "*",
        &[("index.js", "steal()")],
    );
    write_package(&folder("later"), "acme.later", ">=9", &[]);
    let listed = json!([{"source": "./strings/fr"}, {"source": "./strings/code"},
        {"source": "./strings/later"}]);
    let (loaded, sink) = load(root.path(), &listed, &no_fetch(), &unmanaged());
    assert_eq!(loaded[0].as_ref().unwrap().about().id(), "acme.strings-fr");
    let refused = loaded[1].as_ref().unwrap_err();
    assert!(
        refused.contains("index.js: a theme or string package holds only JSON"),
        "{refused}"
    );
    assert!(
        loaded[2]
            .as_ref()
            .unwrap_err()
            .contains("it needs Qordia >=9")
    );
    let types = [
        AuditType::StringsLoaded,
        AuditType::StringsRejected,
        AuditType::StringsRejected,
    ];
    assert_eq!(sink.types(), types);
    let records = sink.records();
    let ids = records
        .iter()
        .map(|record| record.strings.clone().unwrap().id);
    let ids: Vec<Option<String>> = ids.collect();
    assert_eq!(
        ids,
        [
            Some("acme.strings-fr".into()),
            None,
            Some("acme.later".into())
        ]
    );
    assert_eq!(records[1].code, Some(ErrorCode::InvalidInput));
}

#[test]
fn policy_judges_where_a_string_package_comes_from_and_the_desk_keeps_one_it_pins() {
    let root = tempfile::tempdir().unwrap();
    write_package(
        &root.path().join("desk/strings/fr"),
        "acme.strings-fr",
        "*",
        &[],
    );
    let pinned_only = machine_policy(json!({"RequireModuleIntegrity": true}));
    let folder = json!([{"source": "./strings/fr"}]);
    let (loaded, _) = load(root.path(), &folder, &no_fetch(), &pinned_only);
    let refused = loaded[0].as_ref().unwrap_err();
    assert!(
        refused.starts_with("the string package at file:///"),
        "{refused}"
    );

    let manifest = package_manifest("acme.strings-fr", "*");
    let french = br#"{"acme.toasts.title": "Notifications"}"#;
    let tgz = packed(&[
        ("qordia-strings.json", manifest.as_bytes()),
        ("strings/fr.json", french),
    ]);
    let listed = json!([{"source": TARBALL, "integrity": Integrity::of(&tgz).to_string()}]);
    let (loaded, _) = load(
        root.path(),
        &listed,
        &served_from(TARBALL, &tgz),
        &pinned_only,
    );
    assert_eq!(loaded[0].as_ref().unwrap().about().id(), "acme.strings-fr");
    let (unpacked, copy) = kept(root.path(), &tgz);
    forget_unpinned(
        &desk_in(root.path(), "strings", &listed),
        &cache(root.path()),
    )();
    assert!(unpacked.is_dir() && copy.is_file());
}

#[test]
fn a_module_page_gets_its_strings_in_the_locale_picked_and_loads_again_when_it_changes() {
    let root = tempfile::tempdir().unwrap();
    let manifest = fixture_manifest();
    let mut modules = registry_of(&manifest, &[toasts(), settings_page()]);
    let team = parse_team(br#"{"settings": {"qordia.desk.locale": "fr"}}"#).unwrap();
    let mut left_out = Vec::new();
    let loaded = translated(root.path());
    let (_, strings, _) = settle(
        &mut modules,
        Ok(None),
        loaded,
        everyones(team),
        &mut left_out,
    );
    assert!(
        left_out.is_empty(),
        "the team picks a locale of the desk's: {left_out:?}"
    );
    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    desk.runtime = desk
        .runtime
        .with_strings(strings, Locale::parse("de-CH").ok());
    let (desk, opened) = start(desk);
    let (toasts, page) = (
        window(&opened, "acme.toasts"),
        window(&opened, "acme.settings"),
    );
    let french = json!({"chain": ["fr", "en"], "strings": {"fr": {"title": "Notifications"}}});
    assert_eq!(strings_of(&desk, &toasts), french, "its module's only");
    let refused = desk.call(&window(&opened, "blotter"), Command::GetStrings, &json!({}));
    assert_eq!(refused.refusal().code, ErrorCode::PermissionDenied);

    desk.host.take();
    set_any(&desk, &page, "qordia.desk.locale", &json!("system")).ok();
    let reloaded = desk.host.take().into_iter();
    let reloaded: Vec<Request> = reloaded
        .filter(|r| matches!(r, Request::Reload(_)))
        .collect();
    assert_eq!(reloaded.len(), 2, "{reloaded:?}");
    for instance in [&toasts, &page] {
        assert!(reloaded.contains(&Request::Reload(instance.clone())));
    }
    let german =
        json!({"chain": ["de-CH", "de", "en"], "strings": {"de": {"title": "Mitteilungen"}}});
    assert_eq!(strings_of(&desk, &toasts), german, "the system's locale");
}

/// The number of windows `requests` loads again.
fn reloads(requests: &[Request]) -> usize {
    let reload = |request: &&Request| matches!(request, Request::Reload(_));
    requests.iter().filter(reload).count()
}

#[test]
fn pages_load_again_only_when_their_locales_change_and_the_resolver_hides_first() {
    let root = tempfile::tempdir().unwrap();
    let manifest = fixture_manifest();
    let pages = [toasts(), settings_page(), resolver("acme.resolver")];
    let mut modules = registry_of(&manifest, &pages);
    let loaded = translated(root.path());
    let (_, strings, _) = settle(
        &mut modules,
        Ok(None),
        loaded,
        Team::default(),
        &mut Vec::new(),
    );
    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    desk.runtime = desk.runtime.with_strings(strings, None);
    let (desk, opened) = start(desk);
    let ids = ["acme.toasts", "acme.settings", "acme.resolver"];
    let [toasts, page, resolver] = ids.map(|id| window(&opened, id));
    assert!(listen(&desk, &resolver, true).ok().is_null());
    assert_eq!(strings_of(&desk, &toasts)["chain"], json!(["en"]));

    desk.host.take();
    set_any(&desk, &page, "qordia.desk.locale", &json!("en")).ok();
    assert_eq!(reloads(&desk.host.take()), 0, "the same locales");
    set_any(&desk, &page, "qordia.desk.locale", &json!("fr")).ok();
    let requests = desk.host.take();
    assert_eq!(reloads(&requests), 3, "{requests:?}");
    let at = |wanted: Request| requests.iter().position(|request| *request == wanted);
    let hidden = at(Request::Show(resolver.clone(), false)).unwrap();
    assert!(hidden < at(Request::Reload(resolver)).unwrap());
    for instance in [toasts, page] {
        assert_eq!(
            at(Request::Show(instance, false)),
            None,
            "it stays as it is"
        );
    }
}

#[test]
fn the_next_users_pages_load_again_when_their_locale_changes() {
    let (mut desk, opened) = signed_in_with(&[toasts(), settings_page()]);
    let german = Locale::parse("de").ok();
    desk.runtime = desk.runtime.with_strings(Strings::default(), german);
    // The settings page sets the user's locale to English, once the toasts page has its strings.
    let in_english = |opened: &[(String, InstanceId)]| {
        let toasts = window(opened, "acme.toasts");
        assert_eq!(strings_of(&desk, &toasts)["chain"], json!(["de", "en"]));
        desk.host.take();
        let page = window(opened, "acme.settings");
        set_any(&desk, &page, "qordia.desk.locale", &json!("en")).ok();
        reloads(&desk.host.take())
    };
    assert_eq!(in_english(&opened), 2);
    sign_out(&desk);
    desk.user.set("bob");
    sign_in(&desk);
    assert_eq!(in_english(&by_app(open_asked(&desk))), 2, "bob's pages");
}
