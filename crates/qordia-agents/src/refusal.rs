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
    /// The tool changes something, and nobody can approve it.
    #[error("the tool changes something, and agents may only use tools that read")]
    NeedsApproval,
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
            Self::TooManyCalls => "tooManyCalls",
            Self::TooManyWaiting => "tooManyWaiting",
        }
    }
}

impl Classify for Refusal {
    fn code(&self) -> ErrorCode {
        match self {
            Self::NotForAgents | Self::NotListed | Self::NeedsApproval => {
                ErrorCode::PermissionDenied
            }
            Self::TooManyCalls | Self::TooManyWaiting => ErrorCode::LimitExceeded,
        }
    }

    fn details(&self) -> Map<String, Value> {
        Map::from_iter([("reason".to_owned(), self.reason().into())])
    }
}
