//! What agents did, and what policy did about them.

use core::time::Duration;

use qordia_core::{AppId, ApprovalId, ErrorCode};
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditProgram, AuditType};

use crate::event::{Caller, Failure};
use crate::telemetry::TraceId;

/// One use of a tool by an agent.
#[derive(Clone, Copy, Debug)]
pub struct ToolUse<'a> {
    /// The tool.
    pub name: &'a str,
    /// The size of what the agent gave, as JSON.
    pub input_bytes: usize,
    /// The size of what it got, as JSON: 0 when it was refused or failed.
    pub output_bytes: usize,
    /// How long it waited.
    pub took: Duration,
    /// The approval that allowed it, if it needed one.
    pub approval: Option<&'a ApprovalId>,
    /// The trace id that the agent gave the call, if it gave one.
    pub trace: Option<TraceId>,
    /// The MCP server whose tool it is, if the call went to one.
    pub at: Option<Reached<'a>>,
}

/// A model or an MCP server that a request went to.
#[derive(Clone, Copy, Debug)]
pub struct Reached<'a> {
    /// Its id.
    pub endpoint: &'a str,
    /// The HTTP status of its reply, if it gave one.
    pub status: Option<u16>,
}

/// One request of an agent's to a model.
#[derive(Clone, Copy, Debug)]
pub struct ModelUse<'a> {
    /// Where it went.
    pub at: Reached<'a>,
    /// The model, if the request names one.
    pub name: Option<&'a str>,
    /// How long it took, to the end of the reply.
    pub took: Duration,
    /// The tokens that the model read, if the reply counts them: those it had cached too.
    pub input_tokens: Option<u64>,
    /// The tokens that it wrote, likewise.
    pub output_tokens: Option<u64>,
}

/// A question to the person at the desk: whether an agent may use a tool, or come in.
#[derive(Clone, Copy, Debug)]
pub struct Asking<'a> {
    /// Its id.
    pub id: &'a ApprovalId,
    /// The agent.
    pub agent: Caller<'a>,
    /// The tool, if it is about one.
    pub tool: Option<&'a str>,
    /// The program that asks to come in, if one does and the desk knows anything of it.
    pub program: Option<&'a AuditProgram>,
}

/// The kind of a context, and where it came from.
#[derive(Clone, Copy, Debug)]
pub struct Received<'a> {
    /// Its type.
    pub context_type: &'a str,
    /// The channel it came on.
    pub channel: Option<&'a str>,
    /// The id of the app that sent it.
    pub from: &'a str,
}

/// Something an agent did, or that policy did about one.
#[derive(Clone, Copy, Debug)]
pub enum AgentEvent<'a> {
    /// An agent's instance joined the desk.
    Connected {
        /// The agent.
        agent: Caller<'a>,
        /// The program that it runs in outside the desk, if the desk knows anything of it.
        program: Option<&'a AuditProgram>,
    },
    /// An agent's instance left the desk.
    Stopped(Caller<'a>),
    /// An agent used a tool, or was refused it. Each has a record.
    Called {
        /// The agent.
        agent: Caller<'a>,
        /// The tool.
        tool: ToolUse<'a>,
        /// Why it failed, if it did.
        failed: Option<Failure<'a>>,
    },
    /// An agent asked for a tool once it had used up its calls: one record counts these at the end
    /// of the minute.
    OverLimit {
        /// The agent.
        agent: Caller<'a>,
        /// The tool.
        tool: ToolUse<'a>,
        /// Why it was refused.
        why: Failure<'a>,
    },
    /// An agent asked a model something. Each has a record.
    ModelCalled {
        /// The agent.
        agent: Caller<'a>,
        /// The model.
        model: ModelUse<'a>,
        /// Why it failed, if it did.
        failed: Option<Failure<'a>>,
    },
    /// A context reached an agent that listens for it.
    Received {
        /// The agent.
        agent: Caller<'a>,
        /// The context.
        context: Received<'a>,
    },
    /// An agent in the desk's manifest was left out, by policy.
    Rejected {
        /// The agent.
        app: &'a AppId,
        /// Why.
        why: Failure<'a>,
    },
    /// A model or MCP server in the desk's manifest was left out.
    EndpointRejected {
        /// Its id.
        endpoint: &'a str,
        /// Why.
        why: Failure<'a>,
    },
    /// The person at the desk stopped an agent, for the rest of the run.
    Interrupted(&'a AppId),
    /// The person at the desk was asked something. Each has a record.
    Asked(Asking<'a>),
    /// They answered, or something else did for them. Each has a record.
    Answered(Asking<'a>, ApprovalAnswer),
}

impl<'a> AgentEvent<'a> {
    pub(crate) const fn kind(self) -> AuditType {
        match self {
            Self::Connected { .. } => AuditType::AgentConnected,
            Self::Stopped(_) => AuditType::AgentStopped,
            Self::Called { .. } | Self::OverLimit { .. } => AuditType::AgentCalled,
            Self::ModelCalled { .. } => AuditType::ModelCalled,
            Self::Received { .. } => AuditType::AgentReceived,
            Self::Rejected { .. } => AuditType::AgentRejected,
            Self::EndpointRejected { .. } => AuditType::EndpointRejected,
            Self::Interrupted(_) => AuditType::AgentInterrupted,
            Self::Asked(_) => AuditType::ApprovalAsked,
            Self::Answered(..) => AuditType::ApprovalAnswered,
        }
    }

    pub(crate) const fn failure(self) -> Option<(ErrorCode, Option<&'a str>)> {
        match self {
            Self::Called {
                failed: Some(why), ..
            }
            | Self::ModelCalled {
                failed: Some(why), ..
            }
            | Self::OverLimit { why, .. }
            | Self::Rejected { why, .. }
            | Self::EndpointRejected { why, .. } => Some((why.code, Some(why.reason))),
            Self::Connected { .. }
            | Self::Stopped(_)
            | Self::Called { failed: None, .. }
            | Self::ModelCalled { failed: None, .. }
            | Self::Received { .. }
            | Self::Interrupted(_)
            | Self::Asked(_)
            | Self::Answered(..) => None,
        }
    }

    /// What makes records of its type the same, for counting repeats.
    pub(crate) fn sameness(self) -> (&'a str, &'a str) {
        match self {
            Self::Connected { agent, .. }
            | Self::Stopped(agent)
            | Self::Called { agent, .. }
            | Self::ModelCalled { agent, .. }
            | Self::OverLimit { agent, .. }
            | Self::Asked(Asking { agent, .. })
            | Self::Answered(Asking { agent, .. }, _) => (agent.id(), ""),
            Self::Received { agent, context } => (agent.id(), context.context_type),
            Self::Rejected { app, .. } | Self::Interrupted(app) => (app.as_str(), ""),
            Self::EndpointRejected { endpoint, .. } => (endpoint, ""),
        }
    }
}
