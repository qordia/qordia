//! Why an agent may not do what it asks for.

use qordia_core::{Classify, ErrorCode, Limit};
use serde_json::{Map, Value};

/// Why an agent may not do what it asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// No tool covers it.
    #[error("no agent may do this")]
    NotForAgents,
    /// The agent's manifest entry does not list the tool.
    #[error("the agent needs the tool in `agent.tools` in the desk's manifest")]
    NotListed,
    /// The tool needs approval, and the desk cannot ask anyone for it.
    #[error("the tool needs the user's approval, and the desk cannot ask for it")]
    NeedsApproval,
    /// The agent waits for another approval, or [`Limit::PendingApprovals`] of them wait.
    #[error("another approval has yet to be answered")]
    ApprovalPending,
    /// The person said no.
    #[error("the user did not allow it")]
    Denied,
    /// The person did not answer within [`APPROVAL_WAIT`](crate::APPROVAL_WAIT).
    #[error("the user did not answer in time")]
    NoAnswer,
    /// The person closed the approval's window.
    #[error("the user closed the approval's window")]
    Closed,
    /// Nobody is signed in who could answer.
    #[error("the user's session is locked or over")]
    SessionEnded,
    /// The agent gave up on its call.
    #[error("the agent cancelled the call")]
    Withdrawn,
    /// The person stopped the agent.
    #[error("the user stopped the agent")]
    Stopped,
    /// The agent made [`Limit::AgentCallsPerMinute`] calls in the last minute.
    #[error("an agent makes at most {} calls a minute", Limit::AgentCallsPerMinute.max())]
    TooManyCalls,
    /// [`Limit::AgentIntentsWaiting`] of the agent's intents wait for a result.
    #[error("at most {} of an agent's intents wait for a result", Limit::AgentIntentsWaiting.max())]
    TooManyWaiting,
}

impl Refusal {
    /// Its name for programs.
    const fn reason(self) -> &'static str {
        match self {
            Self::NotForAgents => "notForAgents",
            Self::NotListed => "notListed",
            Self::NeedsApproval => "needsApproval",
            Self::ApprovalPending => "approvalPending",
            Self::Denied => "denied",
            Self::NoAnswer => "noAnswer",
            Self::Closed => "closed",
            Self::SessionEnded => "sessionEnded",
            Self::Withdrawn => "withdrawn",
            Self::Stopped => "stopped",
            Self::TooManyCalls => "tooManyCalls",
            Self::TooManyWaiting => "tooManyWaiting",
        }
    }
}

impl Classify for Refusal {
    fn code(&self) -> ErrorCode {
        match self {
            Self::ApprovalPending | Self::TooManyCalls | Self::TooManyWaiting => {
                ErrorCode::LimitExceeded
            }
            _ => ErrorCode::PermissionDenied,
        }
    }

    fn details(&self) -> Map<String, Value> {
        Map::from_iter([("reason".to_owned(), self.reason().into())])
    }
}
