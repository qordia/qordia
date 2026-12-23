//! What responses say to the runtime when it asks in an instance's name.

use qordia_core::{Classify, ErrorCode};
use qordia_fdc3::Answered;
use serde_json::{Value, json};

fn answered(kind: &str, payload: &Value) -> Answered {
    let meta = json!({
        "requestUuid": "r1", "responseUuid": "a1", "timestamp": "2026-12-02T11:30:00.000Z",
    });
    let response = json!({ "type": kind, "meta": meta, "payload": payload });
    let answered = Answered::by(&serde_json::from_value(response).unwrap()).unwrap();
    assert_eq!((&*answered.request, &*answered.kind), ("r1", kind));
    answered
}

#[test]
fn a_response_brings_a_context_with_its_metadata() {
    let context = json!({ "type": "fdc3.instrument" });
    let metadata = json!({
        "source": { "appId": "blotter" }, "timestamp": "2026-12-02T11:30:00.000Z", "traceId": "t",
    });
    let current = json!({ "context": context, "metadata": metadata });
    let result = json!({ "intentResult": { "context": context }, "resultMetadata": metadata });
    for (kind, payload) in [
        ("getCurrentContextResponse", current),
        ("raiseIntentResultResponse", result),
    ] {
        let answered = answered(kind, &payload);
        assert_eq!(answered.followed_by(), None);
        let (brought, said) = answered.outcome.unwrap().context().unwrap();
        assert_eq!(Value::Object(brought), context, "{kind}");
        assert_eq!(said.map(Value::Object), Some(metadata.clone()), "{kind}");
    }
    let nothing = json!({ "context": null, "metadata": null });
    let nothing = answered("getCurrentContextResponse", &nothing).outcome;
    assert_eq!(nothing.unwrap().context(), None);
}

#[test]
fn the_first_response_to_a_raise_is_followed_by_its_result() {
    let resolution = json!({ "source": { "appId": "chart" }, "intent": "ViewChart" });
    let handled = json!({ "intentResolution": resolution });
    let failed = json!({ "error": "NoAppsFound" });
    for kind in ["raiseIntentResponse", "raiseIntentForContextResponse"] {
        let follows = answered(kind, &handled).followed_by();
        assert_eq!(follows, Some("raiseIntentResultResponse"), "{kind}");
        assert_eq!(answered(kind, &failed).followed_by(), None, "{kind}");
    }
}

#[test]
fn an_fdc3_error_has_the_nearest_code_of_ours() {
    for (error, code) in [
        ("AccessDenied", ErrorCode::PermissionDenied),
        ("NoChannelFound", ErrorCode::NotFound),
        ("MalformedContext", ErrorCode::InvalidInput),
        ("CreationFailed", ErrorCode::Unavailable),
    ] {
        let failed = answered("getCurrentContextResponse", &json!({ "error": error }));
        let failed = failed.outcome.unwrap_err();
        assert_eq!(failed.code(), code, "{error}");
        assert!(failed.to_string().contains(error));
    }
}
