//! Why an agent may not do what it asks for.

use qordia_core::{Classify, ErrorCode, Limit};
use qordia_manifest::Unfilled;
use serde_json::{Map, Value};

/// Why an agent may not do what it asks for.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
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
    /// None of the agent's endpoints covers the URL.
    #[error("the agent needs an endpoint for this URL in `agent.endpoints` in the desk's manifest")]
    NoEndpoint,
    /// The user keeps no key for the endpoint that needs one.
    #[error("the endpoint needs a key, which `qordia key set` keeps for the user")]
    NoKey,
    /// The request to an MCP server is not one JSON-RPC message that every parser reads the same.
    #[error("the request is not one plain JSON-RPC message")]
    Unclear,
    /// A header of the request to an MCP server says another thing than its body.
    #[error("a header of the request disagrees with its body")]
    HeaderDiffers,
    /// The request asks an MCP server for more than tools.
    #[error("an agent can only list and use the tools of an MCP server")]
    OnlyTools,
    /// The body of a request is larger than this limit.
    #[error("the body of such a request has at most {} bytes", .0.max())]
    TooLarge(Limit),
    /// The agent made [`Limit::GatewayRequestsPerMinute`] requests in the last minute.
    #[error("an agent makes at most {} requests a minute", Limit::GatewayRequestsPerMinute.max())]
    TooManyRequests,
    /// [`Limit::AgentIntentsWaiting`] of the agent's intents wait for a result.
    #[error("at most {} of an agent's intents wait for a result", Limit::AgentIntentsWaiting.max())]
    TooManyWaiting,
    /// The context may not be in the arguments of the native app that it is for.
    #[error(transparent)]
    Unfilled(Unfilled),
    /// An approval cannot show whole what a native app would start with.
    #[error(
        "the user could not see all that the app would start with: a context may make at most {} \
         arguments, each of at most {} characters that people can see",
        Limit::ApprovalFields.max(),
        Limit::ApprovalTextChars.max()
    )]
    NotShown,
}

impl Refusal {
    /// Its name for programs.
    const fn reason(&self) -> &'static str {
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
            Self::NoEndpoint => "noEndpoint",
            Self::NoKey => "noKey",
            Self::Unclear => "unclear",
            Self::HeaderDiffers => "headerDiffers",
            Self::OnlyTools => "onlyTools",
            Self::TooLarge(_) => "tooLarge",
            Self::TooManyRequests => "tooManyRequests",
            Self::Unfilled(_) => "unfilled",
            Self::NotShown => "notShown",
        }
    }
}

impl Classify for Refusal {
    fn code(&self) -> ErrorCode {
        match self {
            Self::ApprovalPending
            | Self::TooManyCalls
            | Self::TooManyWaiting
            | Self::TooLarge(_)
            | Self::TooManyRequests => ErrorCode::LimitExceeded,
            _ => ErrorCode::PermissionDenied,
        }
    }

    fn details(&self) -> Map<String, Value> {
        Map::from_iter([("reason".to_owned(), self.reason().into())])
    }
}
