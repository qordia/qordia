//! The team's defaults a desk loads as it starts: from beside its manifest or a URL, as policy
//! allows, refused when they are not valid or not what the manifest pins, recorded either way,
//! then laid over the desk's settings, keys and theme.

use std::fs;
use std::sync::Arc;

use qordia_audit::fakes::{RecordedAudit, recorded};
use qordia_core::ErrorCode;
use qordia_manifest::{Integrity, Manifest, TeamDefaults, parse_team};
use qordia_policy::Policies;
use qordia_runtime::{Oversight, load_team, settle};
use qordia_types::audit_event_v1::AuditType;
use serde_json::{Value, json};

use crate::auditing::clock;
use crate::choosing::{registry_of, start, window};
use crate::loading::{desk_in, fixture_manifest, machine_policy, unmanaged};
use crate::pinning::served_from;
use crate::settings::{get, set, toasts};
use crate::support::{CannedFetch, desk_with, no_fetch, now};
use crate::theming::{pick, theme};

const ADMIN: &str = "https://admin.acme.example/team.json";
const ELSEWHERE: &str = "https://cdn.example/team.json";
const TEAM: &[u8] = br#"{"settings": {"qordia.dock.position": "top"}}"#;

/// What the desk of `manifest` loads through `fetch` under `policies`, and what its auditor
/// recorded.
fn load(
    manifest: &Manifest,
    fetch: &CannedFetch,
    policies: &Policies,
) -> (Result<Option<TeamDefaults>, String>, Arc<RecordedAudit>) {
    let (audit, sink) = recorded(clock());
    let oversight = Oversight {
        policies,
        audit: &audit,
    };
    (now(load_team(manifest, fetch, oversight)), sink)
}

fn team_at(source: &str, pin: Option<&[u8]>) -> Value {
    let integrity = pin.map(|bytes| Integrity::of(bytes).to_string());
    json!({"source": source, "integrity": integrity})
}

#[test]
fn a_desk_that_names_no_team_loads_none() {
    let (loaded, sink) = load(&fixture_manifest(), &no_fetch(), &unmanaged());
    assert_eq!(loaded, Ok(None));
    assert_eq!(sink.types(), []);
}

#[test]
fn a_teams_file_beside_the_manifest_loads_and_is_recorded() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("desk")).unwrap();
    fs::write(root.path().join("desk/team.json"), TEAM).unwrap();
    let desk = desk_in(root.path(), "team", &json!({"source": "./team.json"}));
    let (loaded, sink) = load(&desk, &no_fetch(), &unmanaged());
    let loaded = loaded.unwrap().unwrap();
    assert_eq!(loaded.settings["qordia.dock.position"], "top");
    assert_eq!(sink.types(), [AuditType::TeamLoaded]);
    let recorded = sink.records()[0].team.clone().unwrap().url.unwrap();
    assert!(recorded.ends_with("/desk/team.json"), "{recorded}");
}

#[test]
fn a_teams_file_that_is_not_valid_or_not_what_the_manifest_pins_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let invalid = served_from(ADMIN, br#"{"hotkeys": {"qordia.launcher.show": "K"}}"#);
    let desk = desk_in(root.path(), "team", &team_at(ADMIN, None));
    let (loaded, sink) = load(&desk, &invalid, &unmanaged());
    let refused = loaded.unwrap_err();
    assert!(
        refused.starts_with("invalid team defaults https://"),
        "{refused}"
    );
    assert_eq!(sink.types(), [AuditType::TeamRejected]);
    assert_eq!(sink.records()[0].code, Some(ErrorCode::InvalidInput));

    let pinned = desk_in(root.path(), "team", &team_at(ADMIN, Some(TEAM)));
    let (loaded, _) = load(&pinned, &served_from(ADMIN, TEAM), &unmanaged());
    assert!(loaded.unwrap().is_some());
    let (loaded, _) = load(&pinned, &served_from(ADMIN, b"{}"), &unmanaged());
    let tampered = loaded.unwrap_err();
    let pins = "are not the team defaults the desk pins: they do not match its integrity";
    assert!(tampered.ends_with(pins), "{tampered}");
}

#[test]
fn policy_judges_where_a_teams_file_ends_up_unless_the_manifest_pins_it() {
    let root = tempfile::tempdir().unwrap();
    let policy = machine_policy(json!({"AllowedManifestUrls": ["https://admin.acme.example/"]}));
    let unpinned = desk_in(root.path(), "team", &team_at(ADMIN, None));
    let redirected = served_from(ELSEWHERE, TEAM);
    let (loaded, sink) = load(&unpinned, &redirected, &policy);
    let refused = loaded.unwrap_err();
    assert!(refused.contains("AllowedManifestUrls"), "{refused}");
    assert_eq!(sink.records()[0].code, Some(ErrorCode::PermissionDenied));

    let pinned = desk_in(root.path(), "team", &team_at(ELSEWHERE, Some(TEAM)));
    let (loaded, sink) = load(&pinned, &redirected, &policy);
    assert!(
        loaded.unwrap().is_some(),
        "the manifest that pins it is trusted"
    );
    let recorded = sink.records()[0].team.clone().unwrap().url;
    assert_eq!(recorded.as_deref(), Some(ELSEWHERE));
}

#[test]
fn the_teams_values_and_tokens_apply_until_the_user_gives_their_own() {
    let manifest = fixture_manifest();
    let mut modules = registry_of(&manifest, &[toasts()]);
    let team = br#"{"settings": {"acme.toasts.seconds": 6, "acme.toasts.colour": "red",
        "qordia.desk.themeMode": "dark"},
        "theme": {"color": {"accent": {"$value": {"colorSpace": "srgb", "components": [0.6, 0, 0]}}}}}"#;
    let mut left_out = Vec::new();
    let team = Ok(Some(parse_team(team).unwrap()));
    let (stack, _) = settle(&mut modules, Ok(None), Vec::new(), team, &mut left_out);
    assert_eq!(left_out.len(), 1);
    assert!(left_out[0].starts_with("in the team's defaults, at settings[\"acme.toasts.colour\"]"));
    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    desk.runtime = desk.runtime.with_theme(stack.unwrap());
    let (desk, opened) = start(desk);
    let (toasts, blotter) = (window(&opened, "acme.toasts"), window(&opened, "blotter"));
    assert_eq!(get(&desk, &toasts, "seconds").ok(), 6);
    let shown = theme(&desk, &blotter);
    assert_eq!(
        (&shown["choice"], &shown["mode"]),
        (&json!("dark"), &json!("dark"))
    );
    assert_eq!(shown["variables"]["--q-color-accent"], "#990000");

    set(&desk, &toasts, "seconds", &json!(9)).ok();
    pick(&desk, &blotter, "light").ok();
    assert_eq!(get(&desk, &toasts, "seconds").ok(), 9);
    assert_eq!(theme(&desk, &blotter)["choice"], "light");
}

#[test]
fn the_desk_does_without_a_theme_or_team_that_is_refused_or_tokens_that_do_not_resolve() {
    let mut modules = registry_of(&fixture_manifest(), &[]);
    let team = br#"{"theme": {"color": {"accent": {"$value": "{color.nope}"}}}}"#;
    let mut left_out = vec!["a module".to_owned()];
    let team = Ok(Some(parse_team(team).unwrap()));
    let refused = Err("the theme holds code".to_owned());
    let (stack, _) = settle(&mut modules, refused, Vec::new(), team, &mut left_out);
    assert!(stack.is_none());
    assert_eq!(left_out[..2], ["a module", "the theme holds code"]);
    assert!(
        left_out[2].starts_with("the team's theme is left out\n"),
        "{left_out:?}"
    );

    let unfetched = Err("cannot fetch it".to_owned());
    let mut left_out = Vec::new();
    let (stack, _) = settle(&mut modules, Ok(None), Vec::new(), unfetched, &mut left_out);
    assert!(stack.is_none());
    assert_eq!(left_out, ["cannot fetch it"]);
}
