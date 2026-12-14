//! How the desk keeps layouts and app state.

use core::time::Duration;
use std::collections::BTreeSet;

use qordia_core::Scope;
use qordia_types::manifest_v1::{self as record, LocalMode};
use qordia_types::state_v1::DocumentKind;
use qordia_workspace::{Key, SyncedKind};

use crate::auth::{service, within_desk};
use crate::error::{Issue, Issues};
use crate::model::{RemoteState, State};

const AUTOSAVE: Duration = Duration::from_secs(30);
const SHORTEST_AUTOSAVE: Duration = Duration::from_secs(5);

/// The checked `state` section of `manifest`, with its scopes among `desk`, the desk's.
pub(crate) fn check(
    manifest: &record::PlatformManifest,
    desk: &BTreeSet<Scope>,
    issues: &mut Issues,
) -> State {
    let state = manifest.state.clone().unwrap_or_default();
    let local = state.local.unwrap_or_default();
    let workspace = state.defaults.and_then(|defaults| defaults.workspace);
    State {
        autosave: local
            .autosave_seconds
            .and_then(|seconds| issues.keep(autosave(seconds)))
            .unwrap_or(AUTOSAVE),
        local: local.mode.unwrap_or(LocalMode::Cache),
        remote: state
            .remote
            .map(|remote| services(remote, &manifest.apps, desk, issues))
            .unwrap_or_default(),
        workspace: workspace.and_then(|name| issues.keep(team_workspace(&name))),
    }
}

fn autosave(seconds: i64) -> Result<Duration, Issue> {
    let every = u64::try_from(seconds).map(Duration::from_secs).ok();
    every
        .filter(|every| *every >= SHORTEST_AUTOSAVE)
        .ok_or_else(|| {
            let problem = format!("{seconds} seconds is too short");
            Issue::new("state.local.autosaveSeconds", problem, "use 5 or more")
        })
}

fn team_workspace(name: &str) -> Result<Key, Issue> {
    Key::parse(name).map_err(|error| {
        let fix = "use the name the team's workspace is saved under";
        Issue::new("state.defaults.workspace", error.to_string(), fix)
    })
}

/// The state services of `record`: those that kinds name as their own, and one for the rest. What
/// names the same one twice shares it.
fn services(
    record: record::RemoteState,
    apps: &[record::App],
    desk: &BTreeSet<Scope>,
    issues: &mut Issues,
) -> Vec<RemoteState> {
    let kinds = record.kinds.unwrap_or_default();
    let own = [
        (SyncedKind::Workspace, kinds.workspace),
        (SyncedKind::State, kinds.state),
        (SyncedKind::Settings, kinds.settings),
        (SyncedKind::Theme, kinds.theme),
    ];
    let mut rest = BTreeSet::from(SyncedKind::ALL);
    let mut services: Vec<RemoteState> = Vec::new();
    let mut add = |service: RemoteState| {
        let same = |it: &&mut RemoteState| {
            (&it.url, &it.scopes, it.live) == (&service.url, &service.scopes, service.live)
        };
        match services.iter_mut().find(same) {
            Some(it) => it.kinds.extend(service.kinds),
            None => services.push(service),
        }
    };
    for (kind, service) in own {
        let Some(service) = service else { continue };
        rest.remove(&kind);
        let at = format!("state.remote.kinds.{}", DocumentKind::from(kind));
        let kinds = BTreeSet::from([kind]);
        let service = check_service(&service, &at, kinds, apps, desk, issues);
        service.into_iter().for_each(&mut add);
    }
    let shared = record::KindService {
        url: record.url,
        scopes: record.scopes,
        live: record.live,
    };
    let shared = check_service(&shared, "state.remote", rest, apps, desk, issues);
    let shared = shared.filter(|service| !service.kinds.is_empty());
    shared.into_iter().for_each(&mut add);
    services
}

/// The service in `record`, at the path `at` of the manifest, which keeps `kinds`.
fn check_service(
    record: &record::KindService,
    at: &str,
    kinds: BTreeSet<SyncedKind>,
    apps: &[record::App],
    desk: &BTreeSet<Scope>,
    issues: &mut Issues,
) -> Option<RemoteState> {
    let fix = "use the service's https URL, such as `https://state.acme.example`";
    let url = issues.keep(service(&record.url, &format!("{at}.url"), fix));
    let path = format!("{at}.scopes");
    let scopes = within_desk(&record.scopes, &path, desk, issues);
    if record.scopes.is_empty() {
        let fix = "list a scope that gives an access token for the service";
        issues.push(Issue::new(path, "it is empty", fix));
    }
    for (i, app) in apps.iter().enumerate() {
        let theirs = app.auth.iter().flat_map(|auth| &auth.scopes);
        for scope in theirs.filter(|scope| record.scopes.contains(scope)) {
            // With it, the app could read what every other app keeps there.
            let problem = format!("`{scope}` is for the state service");
            let fix = "remove it, as no app may use the state service itself";
            issues.push(Issue::new(format!("apps[{i}].auth.scopes"), problem, fix));
        }
    }
    Some(RemoteState {
        kinds,
        url: url?,
        scopes,
        live: record.live.unwrap_or(true),
    })
}

#[cfg(test)]
mod tests {
    use qordia_core::Limit;
    use serde_json::{Value, json};
    use url::Url;

    use super::*;
    use crate::model::Manifest;

    /// A desk with `state` that signs in, with an app that has the scope `trades`.
    fn desk(state: &Value) -> Result<Manifest, Vec<String>> {
        let manifest = json!({
            "platform": { "id": "acme", "name": "Acme" },
            "apps": [{
                "appId": "blotter", "title": "Blotter", "type": "web",
                "details": { "url": "blotter/index.html" }, "auth": { "scopes": ["trades"] },
            }],
            "auth": {
                "issuer": "https://login.acme.example", "clientId": "desk",
                "scopes": ["state", "trades"],
            },
            "state": state,
        });
        let location = Url::parse("file:///desk/qordia.json").unwrap();
        let parsed = crate::parse(manifest.to_string().as_bytes(), &location);
        parsed.map_err(|error| {
            let issues = error.issues().iter();
            issues.map(|issue| issue.path.clone()).collect()
        })
    }

    #[test]
    fn a_desk_keeps_its_windows_without_being_told() {
        let state = desk(&json!({})).unwrap().state().clone();
        assert_eq!(state.autosave, Duration::from_secs(30));
        assert_eq!(state.local, LocalMode::Cache);
        assert_eq!((state.remote, state.workspace), (Vec::new(), None));
    }

    #[test]
    fn a_desk_may_keep_nothing_on_disk() {
        let local = json!({ "local": { "mode": "memory" } });
        assert_eq!(desk(&local).unwrap().state().local, LocalMode::Memory);
        assert!(desk(&json!({ "local": { "mode": "disk" } })).is_err());
    }

    #[test]
    fn a_desk_may_have_a_state_service() {
        let remote = json!({ "url": "https://state.acme.example/v", "scopes": ["state"] });
        let desk = desk(&json!({ "remote": remote, "local": { "autosaveSeconds": 5 } })).unwrap();
        let state = desk.state();
        assert_eq!(state.autosave, SHORTEST_AUTOSAVE);
        let [remote] = &*state.remote else {
            panic!("{state:?}")
        };
        assert_eq!(remote.kinds, BTreeSet::from(SyncedKind::ALL));
        assert_eq!(remote.url.as_str(), "https://state.acme.example/v");
        assert!(remote.live);
        let scopes: Vec<&str> = remote.scopes.iter().map(Scope::as_str).collect();
        assert_eq!(scopes, ["state"]);
    }

    /// The state service at `name`.
    fn at(name: &str) -> Value {
        json!({ "url": format!("https://{name}.example"), "scopes": ["state"] })
    }

    /// The services of a desk whose `kinds` name theirs, and what each keeps.
    fn kept(kinds: Value) -> Vec<(String, BTreeSet<SyncedKind>)> {
        let mut remote = at("shared");
        remote["kinds"] = kinds;
        let desk = desk(&json!({ "remote": remote })).unwrap();
        let services = desk.state().remote.iter();
        let host = |service: &RemoteState| service.url.host_str().unwrap().to_owned();
        let kept = services.map(|service| (host(service), service.kinds.clone()));
        kept.collect()
    }

    #[test]
    fn a_kind_of_document_may_have_a_service_of_its_own() {
        let one = |name: &str, kinds: &[SyncedKind]| {
            (
                format!("{name}.example"),
                kinds.iter().copied().collect::<BTreeSet<_>>(),
            )
        };
        let [workspace, settings, state, theme] = SyncedKind::ALL;
        assert_eq!(
            kept(json!({ "workspace": at("layouts") })),
            [
                one("layouts", &[workspace]),
                one("shared", &[settings, state, theme])
            ]
        );
        let twice = json!({ "workspace": at("own"), "settings": at("own"), "theme": at("shared") });
        assert_eq!(
            kept(twice),
            [
                one("own", &[workspace, settings]),
                one("shared", &[state, theme])
            ]
        );
        let all = ["workspace", "state", "settings", "theme"].map(|kind| (kind, at(kind)));
        let names: Vec<_> = kept(all.into_iter().collect())
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(
            names,
            [
                "workspace.example",
                "state.example",
                "settings.example",
                "theme.example"
            ],
            "there is nothing left for the shared one"
        );
        let bad = json!({ "url": "http://layouts.example", "scopes": ["other", "trades"] });
        let mut remote = at("shared");
        remote["kinds"] = json!({ "workspace": bad });
        let problems = desk(&json!({ "remote": remote })).unwrap_err();
        let expected = [
            "state.remote.kinds.workspace.url",
            "state.remote.kinds.workspace.scopes",
            "apps[0].auth.scopes",
        ];
        assert_eq!(problems, expected);
    }

    #[test]
    fn every_problem_is_reported() {
        let long = "a".repeat(Limit::DocumentKeyBytes.max() + 1);
        let problems = desk(&json!({
            "local": { "autosaveSeconds": 4 },
            "remote": { "url": "http://state.acme.example", "scopes": ["trades", "other"] },
            "defaults": { "workspace": long },
        }));
        let expected = [
            "state.local.autosaveSeconds",
            "state.remote.url",
            "state.remote.scopes",
            "apps[0].auth.scopes",
            "state.defaults.workspace",
        ];
        assert_eq!(problems.unwrap_err(), expected);
        let remote = json!({ "url": "https://state.acme.example?a=b", "scopes": [] });
        let problems = desk(&json!({ "remote": remote })).unwrap_err();
        assert_eq!(problems, ["state.remote.url", "state.remote.scopes"]);
    }
}
