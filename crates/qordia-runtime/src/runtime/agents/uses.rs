//! One use of a tool by an agent, and its audit record.

use std::sync::Arc;

use qordia_agents::{Act, Refusal, Wish};
use qordia_audit::{AgentEvent, Auditor, Caller, Event, Failure, ToolUse, TraceId};
use qordia_core::{AppId, ApprovalId, InstanceId, Timestamp, json_length};
use qordia_types::{ErrorCode, PlatformError};

use crate::error::to_platform_error;
use crate::runtime::Ports;
use crate::runtime::answers::Reply;

/// One use of a tool by an agent.
#[derive(Clone)]
pub(in crate::runtime) struct Use {
    pub(super) agent: AppId,
    pub(super) instance: InstanceId,
    pub(super) tool: String,
    pub(super) input_bytes: usize,
    /// The trace id that the agent gave the call, if it gave one.
    pub(super) trace: Option<TraceId>,
    /// The id that the agent may cancel it by, if it gave one.
    pub(super) call: Option<String>,
    pub(super) since: Timestamp,
    /// The visit of the instance that it is part of, or `None` if it had yet to join.
    pub(super) visit: Option<u64>,
    /// The approval that allowed it, or was asked for.
    pub(super) approval: Option<ApprovalId>,
}

impl Use {
    /// What it wants to do, which is `act`.
    pub(super) fn wish(&self, act: Act) -> Wish {
        Wish {
            agent: self.agent.clone(),
            tool: Some(self.tool.clone()),
            act,
        }
    }

    /// Has the auditor record that the desk refused it.
    pub(super) fn refused(&self, audit: &Auditor, refusal: Refusal) {
        let error = to_platform_error(&refusal);
        let (agent, tool) = (self.agent(), self.tool(0, self.since));
        let why = failure(&error);
        audit.record(&Event::Agent(match refusal {
            Refusal::TooManyCalls => AgentEvent::OverLimit { agent, tool, why },
            _ => AgentEvent::Called {
                agent,
                tool,
                failed: Some(why),
            },
        }));
    }

    /// `reply`, which also has the auditor record the use.
    pub(super) fn recorded(self, ports: &Ports, reply: Reply) -> Reply {
        let (audit, clock) = (Arc::clone(&ports.audit), Arc::clone(&ports.clock));
        Box::new(move |answer| {
            let output_bytes = answer.as_ref().map_or(0, json_length);
            audit.record(&Event::Agent(AgentEvent::Called {
                agent: self.agent(),
                tool: self.tool(output_bytes, clock.now()),
                failed: answer.as_ref().err().map(failure),
            }));
            reply(answer);
        })
    }

    pub(super) fn agent(&self) -> Caller<'_> {
        Caller::App(&self.agent, &self.instance)
    }

    /// The use as its record has it, which got `output_bytes` by its `end`.
    pub(super) fn tool(&self, output_bytes: usize, end: Timestamp) -> ToolUse<'_> {
        ToolUse {
            name: &self.tool,
            input_bytes: self.input_bytes,
            output_bytes,
            took: end.saturating_since(self.since),
            approval: self.approval.as_ref(),
            trace: self.trace,
            at: None,
        }
    }
}

/// Why the use of a tool failed, for its record, which never holds what the agent gave the tool: the
/// errors that are about that quote it.
pub(super) fn failure(error: &PlatformError) -> Failure<'_> {
    let reason = match error.code {
        ErrorCode::InvalidInput => "the agent gave something that cannot be used",
        ErrorCode::NotFound => "the desk has nothing of the name that the agent gave",
        _ => &error.message,
    };
    Failure {
        code: error.code,
        reason,
    }
}
