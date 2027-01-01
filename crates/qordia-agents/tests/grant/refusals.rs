//! What the desk says as it refuses an agent.

use qordia_agents::Refusal;
use qordia_core::{Classify, ErrorCode};

#[test]
fn a_refusal_says_why_and_is_an_error_apps_know() {
    for (refusal, code, reason) in [
        (
            Refusal::NotForAgents,
            ErrorCode::PermissionDenied,
            "notForAgents",
        ),
        (Refusal::NotListed, ErrorCode::PermissionDenied, "notListed"),
        (
            Refusal::NeedsApproval,
            ErrorCode::PermissionDenied,
            "needsApproval",
        ),
        (
            Refusal::ApprovalPending,
            ErrorCode::LimitExceeded,
            "approvalPending",
        ),
        (Refusal::Denied, ErrorCode::PermissionDenied, "denied"),
        (Refusal::NoAnswer, ErrorCode::PermissionDenied, "noAnswer"),
        (Refusal::Closed, ErrorCode::PermissionDenied, "closed"),
        (
            Refusal::SessionEnded,
            ErrorCode::PermissionDenied,
            "sessionEnded",
        ),
        (Refusal::Stopped, ErrorCode::PermissionDenied, "stopped"),
        (
            Refusal::TooManyCalls,
            ErrorCode::LimitExceeded,
            "tooManyCalls",
        ),
        (
            Refusal::TooManyWaiting,
            ErrorCode::LimitExceeded,
            "tooManyWaiting",
        ),
        (
            Refusal::NoEndpoint,
            ErrorCode::PermissionDenied,
            "noEndpoint",
        ),
        (
            Refusal::TooManyRequests,
            ErrorCode::LimitExceeded,
            "tooManyRequests",
        ),
        (Refusal::NotShown, ErrorCode::PermissionDenied, "notShown"),
    ] {
        assert_eq!(refusal.code(), code);
        assert_eq!(refusal.details()["reason"], reason);
    }
    assert_eq!(
        Refusal::TooManyCalls.to_string(),
        "an agent makes at most 60 calls a minute"
    );
}
