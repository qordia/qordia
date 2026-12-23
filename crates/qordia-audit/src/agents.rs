//! What agents did, and what policy did about them.

use core::time::Duration;

use qordia_core::{AppId, ErrorCode};
use qordia_types::audit_event_v1::AuditType;

use crate::event::{Caller, Failure};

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
    Connected(Caller<'a>),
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
}

impl<'a> AgentEvent<'a> {
    pub(crate) const fn kind(self) -> AuditType {
        match self {
            Self::Connected(_) => AuditType::AgentConnected,
            Self::Stopped(_) => AuditType::AgentStopped,
            Self::Called { .. } | Self::OverLimit { .. } => AuditType::AgentCalled,
            Self::Received { .. } => AuditType::AgentReceived,
            Self::Rejected { .. } => AuditType::AgentRejected,
        }
    }

    pub(crate) const fn failure(self) -> Option<(ErrorCode, Option<&'a str>)> {
        match self {
            Self::Called {
                failed: Some(why), ..
            }
            | Self::OverLimit { why, .. }
            | Self::Rejected { why, .. } => Some((why.code, Some(why.reason))),
            Self::Connected(_)
            | Self::Stopped(_)
            | Self::Called { failed: None, .. }
            | Self::Received { .. } => None,
        }
    }

    /// What makes records of its type the same, for counting repeats.
    pub(crate) fn sameness(self) -> (&'a str, &'a str) {
        match self {
            Self::Connected(agent)
            | Self::Stopped(agent)
            | Self::Called { agent, .. }
            | Self::OverLimit { agent, .. } => (agent.id(), ""),
            Self::Received { agent, context } => (agent.id(), context.context_type),
            Self::Rejected { app, .. } => (app.as_str(), ""),
        }
    }
}
