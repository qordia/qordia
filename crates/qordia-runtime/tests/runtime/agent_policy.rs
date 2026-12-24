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

/// The desk with agents as `policies` let it open, with a start workspace of one of them, and the
/// records of its loading.
fn open(policies: &Policies) -> (Manifest, Arc<RecordedAudit>) {
    let mut desk: Value = serde_json::from_slice(&desk_bytes()).unwrap();
    push_agents(&mut desk);
    desk["platform"]["startWorkspace"] = json!("ask");
    let apps = json!([{ "appId": "assistant" }, { "appId": "risk" }]);
    desk["workspaces"] = json!([{ "id": "ask", "title": "Ask", "apps": apps }]);
    let served = Served::default().page(DESK, desk.to_string().as_bytes());
    let (audit, sink) = recorded(clock());
    let oversight = Oversight {
        policies,
        audit: &audit,
    };
    let loaded = now(load_manifest(&link(DESK), oversight, &served, NO_COPIES));
    (loaded.unwrap().0, sink)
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
