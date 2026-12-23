//! What the desk's agents have in hand: their calls in the last minute, and the tools that wait for
//! the desktop agent's answer.

use std::collections::BTreeMap;
use std::sync::Arc;

use qordia_agents::{Calls, Grant, Refusal, Tool};
use qordia_audit::{AgentEvent, Auditor, Caller, Event, Failure, ToolUse};
use qordia_core::{AppId, InstanceId, Timestamp, json_length};
use qordia_fdc3::{Answered, Delivered, Input};
use qordia_types::agent_tool_v1::ToolContext;
use qordia_types::fdc3::AgentResponse;
use qordia_types::{ErrorCode, PlatformError};

use crate::error::{RuntimeError, to_platform_error};
use crate::runtime::Ports;
use crate::runtime::answers::{Answer, Reply};

/// What the desk's agents have in hand.
#[derive(Default)]
pub(in crate::runtime) struct AtWork {
    calls: Calls,
    /// The agents' instances on the desk, each with its agent.
    pub(super) joined: BTreeMap<InstanceId, AppId>,
    /// The tools in use through the desktop agent, which has yet to answer.
    pub(super) waiting: Vec<InUse>,
    /// What happened while the desktop agent was held, to tell of once it is free.
    pub(super) happened: Vec<Happened>,
}

/// A tool in use through the desktop agent.
pub(super) struct InUse {
    pub(super) agent: AppId,
    pub(super) instance: InstanceId,
    /// The `requestUuid` of the request that uses it.
    pub(super) request: String,
    /// The type of the response it waits for, as an instance may give two requests one uuid.
    pub(super) awaits: String,
    pub(super) tool: String,
    /// Whether it raises an intent.
    pub(super) raises: bool,
    /// Whether the runtime made the request, for `call_tool`, so that its answer goes to `reply`
    /// alone. Otherwise the instance did, and gets it as a message.
    pub(super) called: bool,
    /// Takes the answer, and records the use.
    pub(super) reply: Reply,
}

/// What one of the desk's agents did.
pub(in crate::runtime) enum Happened {
    Joined(AppId, InstanceId),
    Left(AppId, InstanceId),
    /// It made an FDC3 request of this type, which no agent may.
    Denied(AppId, InstanceId, &'static str),
    Refused(Use, Refusal),
    Answered(Reply, Result<Answer, PlatformError>),
    /// A context that it listens for reached it.
    Received {
        agent: AppId,
        instance: InstanceId,
        context_type: String,
        channel: Option<String>,
        from: String,
    },
}

/// One use of a tool by an agent.
pub(in crate::runtime) struct Use {
    pub(super) agent: AppId,
    pub(super) instance: InstanceId,
    pub(super) tool: String,
    pub(super) input_bytes: usize,
    pub(super) since: Timestamp,
}

/// An instance that one input to the desktop agent has join the desk or leave it.
pub(super) enum Moved {
    Joins(InstanceId, AppId),
    Leaves(InstanceId),
}

impl Moved {
    pub(super) fn by(input: &Input<'_>) -> Option<Self> {
        match input {
            Input::Connected { instance, app } => Some(Self::Joins(instance.clone(), app.clone())),
            Input::Disconnected { instance } | Input::PageLost { instance } => {
                Some(Self::Leaves((*instance).clone()))
            }
            _ => None,
        }
    }
}

impl Use {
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

    fn agent(&self) -> Caller<'_> {
        Caller::App(&self.agent, &self.instance)
    }

    fn tool(&self, output_bytes: usize, end: Timestamp) -> ToolUse<'_> {
        ToolUse {
            name: &self.tool,
            input_bytes: self.input_bytes,
            output_bytes,
            took: end.saturating_since(self.since),
        }
    }
}

/// Why the use of a tool failed, for its record, which never holds what the agent gave the tool: an
/// error about that quotes it.
fn failure(error: &PlatformError) -> Failure<'_> {
    let reason = match error.code {
        ErrorCode::InvalidInput => "the tool cannot take what the agent gave it",
        _ => &error.message,
    };
    Failure {
        code: error.code,
        reason,
    }
}

impl AtWork {
    /// Whether an agent that has `grant` may have `used` the `tool` it names.
    pub(super) fn admit(&mut self, used: &Use, grant: &Grant, tool: &Tool) -> Result<(), Refusal> {
        let raised = self.waiting.iter().filter(|waits| waits.raises);
        let raised = raised.filter(|waits| waits.agent == used.agent).count();
        self.calls
            .admit(&used.agent, grant, tool, raised, used.since)
    }

    /// Counts a call that `agent` makes at `now`, which no agent may.
    pub(super) fn deny(&mut self, agent: &AppId, now: Timestamp) {
        self.calls.deny(agent, now);
    }

    /// The use that `request` of `instance` makes and that waits for a response of the type
    /// `response`, which waits no more.
    pub(super) fn take(
        &mut self,
        instance: &InstanceId,
        request: &str,
        response: &str,
    ) -> Option<InUse> {
        let place = self.waiting.iter().position(|used| {
            used.instance == *instance && used.request == request && used.awaits == response
        })?;
        Some(self.waiting.remove(place))
    }

    /// Notes a context on its way to an instance, if that is an agent's.
    pub(super) fn received(&mut self, delivered: &Delivered<'_>) {
        if let Some(agent) = self.joined.get(delivered.to) {
            self.happened.push(Happened::Received {
                agent: agent.clone(),
                instance: delivered.to.clone(),
                context_type: delivered.context_type.to_owned(),
                channel: delivered.channel.map(str::to_owned),
                from: delivered.metadata.source.app_id.clone(),
            });
        }
    }

    /// Notes that an agent's instance joined the desk or left it, which ends what it waited for: a
    /// page that loads again joins as the same instance.
    pub(super) fn moved(&mut self, moved: Moved) {
        let (Moved::Joins(instance, _) | Moved::Leaves(instance)) = &moved;
        let left = to_platform_error(&RuntimeError::AgentLeft);
        let ended = self.waiting.extract_if(.., |u| u.instance == *instance);
        let ended = ended.map(|used| Happened::Answered(used.reply, Err(left.clone())));
        self.happened.extend(ended);
        match moved {
            Moved::Joins(instance, agent) => {
                let known = self.joined.insert(instance.clone(), agent.clone());
                if known.is_none() {
                    self.happened.push(Happened::Joined(agent, instance));
                }
            }
            Moved::Leaves(instance) => {
                if let Some(agent) = self.joined.remove(&instance) {
                    self.happened.push(Happened::Left(agent, instance));
                }
            }
        }
    }

    /// Notes the desktop agent's `response` to `instance`, which may end the use of a tool. False
    /// when it answers a request that the runtime made, which the instance does not know of.
    pub(super) fn answered(&mut self, instance: &InstanceId, response: &AgentResponse) -> bool {
        if !self.waiting.iter().any(|used| used.instance == *instance) {
            return true;
        }
        let Some(answered) = Answered::by(response) else {
            return true;
        };
        let used = self.take(instance, &answered.request, &answered.kind);
        let Some(mut used) = used else {
            return true;
        };
        let called = used.called;
        if let Some(next) = answered.followed_by() {
            next.clone_into(&mut used.awaits);
            self.waiting.push(used);
            return !called;
        }
        let answer = match answered.outcome {
            Err(failed) => Err(to_platform_error(&failed)),
            Ok(brought) if called => {
                let (context, metadata) = brought.context().unzip();
                Ok(Answer::Context(ToolContext {
                    context,
                    metadata: metadata.flatten(),
                }))
            }
            Ok(brought) => Ok(Answer::Value(Some(brought.into()))),
        };
        self.happened.push(Happened::Answered(used.reply, answer));
        !called
    }
}
