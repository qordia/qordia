//! The team's defaults a desk loads as it starts: from beside its manifest or a URL, as policy
//! allows, refused when they are not valid or not what the manifest pins, recorded either way,
//! then laid over the desk's settings, keys and theme.

use std::fs;
use std::sync::Arc;

use qordia_audit::fakes::{RecordedAudit, recorded};
use qordia_core::{ErrorCode, InstanceId};
use qordia_manifest::{Integrity, Manifest, TeamDefaults, parse_team};
use qordia_policy::Policies;
use qordia_runtime::{Oversight, Team, forget_unpinned, load_team, settle};
use qordia_types::audit_event_v1::AuditType;
use qordia_windows::WindowSpec;
use serde_json::{Value, json};

use crate::auditing::clock;
use crate::choosing::{by_app, listed_of, registry_from, registry_of, start, window};
use crate::layouts;
use crate::loading::{desk_in, fixture_manifest, machine_policy, overseen, unmanaged};
use crate::pinning::served_from;
use crate::roles::moved_to;
use crate::settings::{get, set, toasts};
use crate::support::{
    CannedFetch, Desk, desk_with, fixture_with, no_fetch, now, sign_in_settings, sign_out,
    signed_in_on,
};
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
) -> (Team, Arc<RecordedAudit>) {
    let (audit, sink) = recorded(clock());
    let oversight = Oversight {
        policies,
        audit: &audit,
    };
    (now(load_team(manifest, fetch, oversight, None)), sink)
}

/// A team with these defaults for everyone.
pub(crate) fn everyones(everyone: TeamDefaults) -> Team {
    Team {
        everyone,
        ..Team::default()
    }
}

/// Why `team`'s one file is refused.
fn refusal(team: Team) -> String {
    assert_eq!(team.everyone, TeamDefaults::default());
    let [refused] = <[String; 1]>::try_from(team.refused).unwrap();
    refused
}

fn team_at(source: &str, pin: Option<&[u8]>) -> Value {
    let integrity = pin.map(|bytes| Integrity::of(bytes).to_string());
    json!({"source": source, "integrity": integrity})
}

#[test]
fn a_desk_that_names_no_team_loads_none() {
    let (loaded, sink) = load(&fixture_manifest(), &no_fetch(), &unmanaged());
    assert_eq!(loaded, Team::default());
    assert_eq!(sink.types(), []);
}

#[test]
fn a_teams_file_beside_the_manifest_loads_and_is_recorded() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("desk")).unwrap();
    fs::write(root.path().join("desk/team.json"), TEAM).unwrap();
    let desk = desk_in(root.path(), "team", &json!({"source": "./team.json"}));
    let (loaded, sink) = load(&desk, &no_fetch(), &unmanaged());
    assert_eq!(loaded.everyone.settings["qordia.dock.position"], "top");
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
    let refused = refusal(loaded);
    assert!(
        refused.starts_with("invalid team defaults https://"),
        "{refused}"
    );
    assert_eq!(sink.types(), [AuditType::TeamRejected]);
    assert_eq!(sink.records()[0].code, Some(ErrorCode::InvalidInput));

    let pinned = desk_in(root.path(), "team", &team_at(ADMIN, Some(TEAM)));
    let (loaded, _) = load(&pinned, &served_from(ADMIN, TEAM), &unmanaged());
    assert_eq!(loaded.everyone.settings["qordia.dock.position"], "top");
    let (loaded, _) = load(&pinned, &served_from(ADMIN, b"{}"), &unmanaged());
    let tampered = refusal(loaded);
    let pins = "is not the team file the desk pins: it does not match its integrity";
    assert!(tampered.ends_with(pins), "{tampered}");
}

#[test]
fn a_pinned_teams_file_opens_from_its_copy_until_the_desk_pins_another() {
    let root = tempfile::tempdir().unwrap();
    let desk = desk_in(root.path(), "team", &team_at(ADMIN, Some(TEAM)));
    let cache = root.path().join("pinned");
    let policies = unmanaged();
    let load =
        |fetch: &CannedFetch| now(load_team(&desk, fetch, overseen(&policies), Some(&cache)));
    let online = load(&served_from(ADMIN, TEAM));
    assert_eq!(online.everyone.settings["qordia.dock.position"], "top");
    assert_eq!(load(&no_fetch()), online);

    forget_unpinned(&desk, &cache)();
    let copy = cache.join(format!("{}.json", Integrity::of(TEAM).key()));
    fs::write(&copy, b"{}").unwrap();
    refusal(load(&no_fetch()));
    assert_eq!(load(&served_from(ADMIN, TEAM)), online);
    assert_eq!(fs::read(&copy).unwrap(), TEAM);

    forget_unpinned(&fixture_manifest(), &cache)();
    assert!(!copy.exists());
}

#[test]
fn policy_judges_where_a_teams_file_ends_up_unless_the_manifest_pins_it() {
    let root = tempfile::tempdir().unwrap();
    let policy = machine_policy(json!({"AllowedManifestUrls": ["https://admin.acme.example/"]}));
    let unpinned = desk_in(root.path(), "team", &team_at(ADMIN, None));
    let redirected = served_from(ELSEWHERE, TEAM);
    let (loaded, sink) = load(&unpinned, &redirected, &policy);
    let refused = refusal(loaded);
    assert!(refused.contains("AllowedManifestUrls"), "{refused}");
    assert_eq!(sink.records()[0].code, Some(ErrorCode::PermissionDenied));

    let pinned = desk_in(root.path(), "team", &team_at(ELSEWHERE, Some(TEAM)));
    let (loaded, sink) = load(&pinned, &redirected, &policy);
    assert_eq!(
        loaded.refused, [""; 0],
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
    let team = everyones(parse_team(team).unwrap());
    let (stack, _, _) = settle(&mut modules, Ok(None), Vec::new(), team, &mut left_out);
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
    let team = everyones(parse_team(team).unwrap());
    let refused = Err("the theme holds code".to_owned());
    let (stack, _, _) = settle(&mut modules, refused, Vec::new(), team, &mut left_out);
    assert!(stack.is_none());
    assert_eq!(left_out[..2], ["a module", "the theme holds code"]);
    assert!(
        left_out[2].starts_with("the theme in the team's defaults is left out\n"),
        "{left_out:?}"
    );

    let unfetched = Team {
        refused: vec!["cannot fetch it".to_owned()],
        ..Team::default()
    };
    let mut left_out = Vec::new();
    let (stack, _, _) = settle(&mut modules, Ok(None), Vec::new(), unfetched, &mut left_out);
    assert!(stack.is_none());
    assert_eq!(left_out, ["cannot fetch it"]);
}

/// A desk with two roles, with the `team` section, if any.
fn granting(team: &Value) -> Manifest {
    fixture_with(|manifest| {
        manifest["auth"] = sign_in_settings();
        manifest["auth"]["roles"] = json!({ "grants": { "trader": ["g1"], "risk": ["g2"] } });
        if !team.is_null() {
            manifest["team"] = team.clone();
        }
    })
}

#[test]
fn the_file_of_each_role_loads_beside_the_one_for_everyone() {
    // The same bytes come from everywhere, and only one file is pinned to them.
    let pinned = |bytes| team_at(ADMIN, Some(bytes));
    let mut team = pinned(b"everyone's");
    team["roles"] = json!({ "trader": pinned(TEAM), "risk": pinned(b"risk's") });
    let (loaded, sink) = load(&granting(&team), &served_from(ADMIN, TEAM), &unmanaged());
    assert_eq!(
        loaded.roles["trader"].settings["qordia.dock.position"],
        "top"
    );
    assert_eq!(loaded.roles.len(), 1);
    assert_eq!(loaded.everyone, TeamDefaults::default());
    assert_eq!(loaded.refused.len(), 2, "{:?}", loaded.refused);
    let [rejected, accepted] = [AuditType::TeamRejected, AuditType::TeamLoaded];
    let mut types = sink.types();
    types.sort_by_key(ToString::to_string);
    assert_eq!(types, [accepted, rejected, rejected]);
}

/// The defaults of a team that gives its accent `red` and the toasts `seconds`.
fn defaults(seconds: i64, red: f64) -> TeamDefaults {
    let accent = json!({ "colorSpace": "srgb", "components": [red, 0, 0] });
    let file = json!({
        "settings": { "acme.toasts.seconds": seconds },
        "theme": { "color": { "accent": { "$value": accent } } },
    });
    parse_team(file.to_string().as_bytes()).unwrap()
}

/// How long the toasts show, and the accent, on `desk` for its user, from a window of each.
fn seen(desk: &Desk, toasts: &InstanceId, blotter: &InstanceId) -> (Value, Value) {
    let seconds = get(desk, toasts, "seconds").ok();
    let shown = theme(desk, blotter);
    (seconds, shown["variables"]["--q-color-accent"].clone())
}

#[test]
fn a_users_roles_give_them_defaults_over_everyones_the_first_by_name_over_the_others() {
    let manifest = granting(&Value::Null);
    let mut modules = registry_of(&manifest, &[toasts()]);
    let mut risk = defaults(8, 0.0);
    let broken = json!({ "color": { "accent": { "$value": "{color.nope}" } } });
    risk.theme = broken.as_object().unwrap().clone();
    let mut trader = defaults(7, 1.0);
    let dark = ("qordia.desk.themeMode".to_owned(), json!("dark"));
    trader.settings.extend([dark]);
    let roles = [("trader", trader), ("risk", risk)];
    let team = Team {
        roles: roles.map(|(role, it)| (role.to_owned(), it)).into(),
        ..everyones(defaults(6, 0.6))
    };
    let mut left_out = Vec::new();
    let (stack, _, roles) = settle(&mut modules, Ok(None), Vec::new(), team, &mut left_out);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out[0].starts_with("the theme in the team's defaults for the role `risk`"));

    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    desk.runtime = desk.runtime.with_theme(stack.unwrap()).with_team(roles);
    desk.idp.set_claim("groups", json!(["elsewhere"]));
    let opened = by_app(signed_in_on(&desk));
    let blotter = window(&opened, "blotter");
    let toasts = window(&opened, "acme.toasts");
    let everyones = (json!(6), json!("#990000"));
    assert_eq!(seen(&desk, &toasts, &blotter), everyones);

    // The modules start again, with what the user has now.
    let now_in = |groups: &[&str]| {
        let requests = moved_to(&desk, groups);
        let [toasts] = layouts::opened(&requests)[..] else {
            panic!("{requests:?}")
        };
        seen(&desk, &toasts.instance, &blotter)
    };
    assert_eq!(now_in(&["g1"]), (json!(7), json!("#ff0000")));
    let both = now_in(&["g1", "g2"]);
    assert_eq!(
        both,
        (json!(8), json!("#ff0000")),
        "risk's theme is left out"
    );
    assert_eq!(now_in(&["g1"]), (json!(7), json!("#ff0000")));
    desk.events.take();
    sign_out(&desk);
    let mut told = desk.events.take().into_iter().map(|(event, _)| event);
    let look = told.rfind(|event| event["type"] == "theme.changed");
    let look = &look.unwrap()["theme"];
    let shown = (&look["mode"], &look["variables"]["--q-color-accent"]);
    assert_eq!(shown, (&json!("light"), &json!("#990000")), "nobody's");
}

#[test]
fn a_role_that_changes_the_look_alone_leaves_the_modules_be() {
    let manifest = granting(&Value::Null);
    let modules = registry_of(&manifest, &[toasts()]);
    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    let mut look = defaults(7, 1.0);
    look.settings.clear();
    desk.runtime = desk.runtime.with_team([("trader".to_owned(), look)].into());
    desk.idp.set_claim("groups", json!(["elsewhere"]));
    let opened = by_app(signed_in_on(&desk));
    let requests = moved_to(&desk, &["g1"]);
    assert_eq!(layouts::opened(&requests), Vec::<&WindowSpec>::new());
    let shown = theme(&desk, &window(&opened, "blotter"));
    assert_eq!(shown["variables"]["--q-color-accent"], "#ff0000");
}

#[test]
fn the_keys_for_a_role_are_checked_against_the_modules_of_that_role() {
    let manifest = granting(&Value::Null);
    let of = |id: &str, role: &str| {
        let command = json!({ "id": format!("{id}.go"), "title": "Go", "hotkey": "Alt+K" });
        let mut listed = listed_of(&json!({
            "id": id, "version": "1.0.0", "engine": "*", "title": id, "main": "index.js",
            "contributes": { "commands": [command] },
        }));
        listed.entry.roles = [role.to_owned()].into();
        listed
    };
    let listed = vec![of("acme.trades", "trader"), of("acme.risk", "risk")];
    let mut modules = registry_from(&manifest, listed);
    let keys = br#"{"hotkeys": {"acme.trades.go": "Alt+K", "acme.risk.go": "Alt+R"}}"#;
    let traders = ("trader".to_owned(), parse_team(keys).unwrap());
    let team = Team {
        roles: [traders].into(),
        ..Team::default()
    };
    let mut left_out = Vec::new();
    settle(&mut modules, Ok(None), Vec::new(), team, &mut left_out);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(
        left_out[0].contains("hotkeys[\"acme.risk.go\"]"),
        "{left_out:?}"
    );
}
