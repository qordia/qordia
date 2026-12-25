//! The agents that machine policy lets a desk have.

use std::sync::Arc;

use proptest::prelude::*;
use proptest::sample::subsequence;
use qordia_audit::fakes::{RecordedAudit, recorded};
use qordia_core::ErrorCode;
use qordia_manifest::Manifest;
use qordia_policy::fakes::FakeSource;
use qordia_policy::{Policies, Read};
use qordia_runtime::{Oversight, admit_runtime, load_manifest, read_policy};
use qordia_types::audit_event_v1::AuditType;
use serde_json::{Value, json};

use crate::agents::push_agents;
use crate::auditing::clock;
use crate::loading::{NO_COPIES, VERSION, unaudited};
use crate::support::{app, desk_for, now};
use crate::trusting::{DESK, Served, desk_bytes, link};

const AGENTS: [&str; 2] = ["assistant", "prices"];

pub(crate) fn policies(machine: Value, user: Value) -> Policies {
    let read = Read {
        machine: Some(machine),
        user: Some(user),
    };
    admit_runtime(read_policy(&FakeSource(Ok(read))), &VERSION, unaudited()).unwrap()
}

/// The desk at `location`, with agents and as `change` leaves it, as `policies` let it open, and the
/// records of its loading.
fn load(
    location: &str,
    policies: &Policies,
    change: impl FnOnce(&mut Value),
) -> (Manifest, Arc<RecordedAudit>) {
    let mut desk: Value = serde_json::from_slice(&desk_bytes()).unwrap();
    push_agents(&mut desk);
    change(&mut desk);
    let served = Served::default().page(location, desk.to_string().as_bytes());
    let (audit, sink) = recorded(clock());
    let oversight = Oversight {
        policies,
        audit: &audit,
    };
    let loaded = now(load_manifest(
        &link(location),
        oversight,
        &served,
        NO_COPIES,
    ));
    (loaded.unwrap().0, sink)
}

/// The desk as `policies` let it open, with a start workspace of one of its agents.
fn open(policies: &Policies) -> (Manifest, Arc<RecordedAudit>) {
    load(DESK, policies, |desk| {
        desk["platform"]["startWorkspace"] = json!("ask");
        let apps = json!([{ "appId": "assistant" }, { "appId": "risk" }]);
        desk["workspaces"] = json!([{ "id": "ask", "title": "Ask", "apps": apps }]);
    })
}

/// The agents on the desk of `manifest`.
fn agents(manifest: &Manifest) -> Vec<&str> {
    let agents = AGENTS.iter().filter(|id| manifest.app(&app(id)).is_some());
    agents.copied().collect()
}

#[test]
fn an_agent_that_policy_refuses_is_off_the_desk_with_a_record() {
    let (manifest, sink) = open(&policies(json!({ "AllowedAgents": ["prices"] }), json!({})));
    assert_eq!(agents(&manifest), ["prices"]);
    assert_eq!(manifest.workspaces()[0].apps, [app("risk")]);
    assert_eq!(
        sink.types(),
        [AuditType::ManifestLoaded, AuditType::AgentRejected]
    );
    let record = sink.records().remove(1);
    assert_eq!(record.app.unwrap().id, "assistant");
    assert_eq!(record.code, Some(ErrorCode::PermissionDenied));
    let reason = record.reason.unwrap();
    assert!(
        reason.starts_with("machine policy, AllowedAgents: "),
        "{reason}"
    );

    let desk = desk_for(manifest, Arc::default());
    desk.runtime.start();
    let refused = desk.runtime.launch_app(&app("assistant")).unwrap_err();
    assert_eq!(refused.to_string(), "the desk has no app `assistant`");
}

/// The ids of the desk's endpoints as `policies` let it open from `location`, and for each one left
/// out, its id and the start of the reason in its record.
fn endpoints(location: &str, policies: &Policies) -> (Vec<String>, Vec<(String, String)>) {
    let endpoint = |id: &str, url: &str| json!({ "id": id, "kind": "model", "url": url, "auth": { "type": "none" } });
    let (manifest, sink) = load(location, policies, |desk| {
        desk["agents"] = json!({ "endpoints": [
            endpoint("claude", "https://api.anthropic.com/v1/"),
            endpoint("local", "http://localhost:11434/v1/"),
            endpoint("own", "https://models.acme.example/"),
        ] });
    });
    let has = manifest.endpoints().iter().map(|it| it.id.clone());
    let rejected = sink.records().into_iter().filter_map(|record| {
        let endpoint = record.endpoint?;
        assert_eq!(record.type_, AuditType::EndpointRejected);
        assert_eq!(record.code, Some(ErrorCode::PermissionDenied));
        let reason = record.reason.unwrap();
        Some((endpoint.id, reason.split(':').next().unwrap().to_owned()))
    });
    (has.collect(), rejected.collect())
}

#[test]
fn an_endpoint_that_policy_refuses_is_off_the_desk_with_a_record() {
    let here = "http://localhost:8080/qordia.json";
    let set = |urls: Value| json!({ "AllowedAgentEndpoints": urls });
    let all = ["claude", "local", "own"];
    assert_eq!(
        endpoints(here, &policies(json!({}), json!({}))),
        (all.map(str::to_owned).to_vec(), vec![])
    );
    let machine = set(json!([
        "https://api.anthropic.com/",
        "http://localhost:11434/v1/"
    ]));
    let user = set(json!([
        "https://api.anthropic.com/v1/",
        "https://models.acme.example/"
    ]));
    let (has, rejected) = endpoints(here, &policies(machine, user));
    assert_eq!(has, ["claude"]);
    let by = |level: &str| format!("{level} policy, AllowedAgentEndpoints");
    assert_eq!(
        rejected,
        [
            ("local".to_owned(), by("user")),
            ("own".to_owned(), by("machine"))
        ]
    );
    for unreadable in [json!([]), json!("https://api.anthropic.com/")] {
        let (has, _) = endpoints(here, &policies(set(unreadable), json!({})));
        assert!(has.is_empty(), "{has:?}");
    }
}

#[test]
fn a_desk_from_the_network_never_reaches_this_computer() {
    let set = json!({ "AllowedAgentEndpoints": ["http://localhost:11434/", "https://models.acme.example/"] });
    let (has, rejected) = endpoints(DESK, &policies(set, json!({})));
    assert_eq!(has, ["own"]);
    let kept_from = "a desk from the network may not reach this computer's own services";
    assert_eq!(rejected[1], ("local".to_owned(), kept_from.to_owned()));
}

proptest! {
    /// Once the computer's policy turns agents off, or cannot be read, no user's policy, and
    /// nothing in the manifest, puts one on the desk. Else both levels must allow each.
    #[test]
    fn a_desk_has_only_the_agents_every_level_allows(
        machine in level(),
        user in level(),
    ) {
        let allows = |level: &Value, id: &str| {
            let enabled = level.get("AgentsEnabled").is_none_or(|on| *on == json!(true));
            let listed = level.get("AllowedAgents").and_then(Value::as_array);
            enabled && listed.is_none_or(|ids| ids.iter().any(|allowed| allowed == id))
        };
        let wanted = AGENTS.into_iter().filter(|id| allows(&machine, id) && allows(&user, id));
        let wanted: Vec<_> = wanted.collect();
        let (manifest, sink) = open(&policies(machine, user));
        prop_assert_eq!(agents(&manifest), &wanted[..]);
        prop_assert!(manifest.app(&app("risk")).is_some(), "no agent, so policy leaves it alone");
        let refused = sink.types().into_iter().filter(|kind| *kind == AuditType::AgentRejected);
        prop_assert_eq!(refused.count(), AGENTS.len() - wanted.len());
    }
}

/// A level that may set each setting of agents.
fn level() -> impl Strategy<Value = Value> {
    let enabled = prop_oneof![
        Just(None),
        Just(Some(json!(true))),
        Just(Some(json!(false))),
        Just(Some(json!("yes"))),
    ];
    let allowed = proptest::option::of(subsequence(AGENTS.to_vec(), 0..=AGENTS.len()));
    (enabled, allowed).prop_map(|(enabled, allowed)| {
        let mut level = serde_json::Map::new();
        level.extend(enabled.map(|enabled| ("AgentsEnabled".to_owned(), enabled)));
        level.extend(allowed.map(|ids| ("AllowedAgents".to_owned(), json!(ids))));
        Value::Object(level)
    })
}
