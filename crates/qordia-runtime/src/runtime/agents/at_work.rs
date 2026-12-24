//! What the desk's agents have in hand: their calls in the last minute, the tools that wait for the
//! desktop agent's answer or the user's, and what they did last.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use qordia_agents::{Act, Approvals, Calls, Grant, Permit, Refusal, Tool, Waiting, Wish};
use qordia_audit::{AgentEvent, Auditor, Caller, Event, Failure, ToolUse, TraceId};
use qordia_core::{AppId, ApprovalId, InstanceId, Limit, Timestamp, json_length};
use qordia_fdc3::{Answered, Delivered, Input, envelope, response_type};
use qordia_types::agent_tool_v1::ToolContext;
use qordia_types::fdc3::{AgentResponse, AppRequest};
use qordia_types::{ErrorCode, PlatformError};

use super::approving::{Decided, Held};
use crate::error::{RuntimeError, to_platform_error};
use crate::runtime::Ports;
use crate::runtime::answers::{Answer, Reply};

/// What the desk's agents have in hand.
#[derive(Default)]
pub(in crate::runtime) struct AtWork {
    calls: Calls,
    /// The agents' instances on the desk, each with its agent, and the number of its visit: a page
    /// that loads again is another visit of the same instance.
    joined: BTreeMap<InstanceId, (AppId, u64)>,
    /// How many visits there were.
    visits: u64,
    /// The tools in use through the desktop agent, which has yet to answer.
    pub(super) waiting: Vec<InUse>,
    /// The approvals that wait for the user, and what they allowed until they sign out.
    pub(super) approvals: Approvals<Held>,
    /// The FDC3 requests that the user has answered about.
    pub(super) decided: Vec<Decided>,
    /// What happened while the desktop agent was held, to tell of once it is free.
    pub(super) happened: Vec<Happened>,
    /// The last [`Limit::AgentActionsShown`] things each agent did, the latest first.
    pub(super) latest: BTreeMap<AppId, VecDeque<Did>>,
    /// Whether what the tray says of agents has changed since it was last told.
    pub(super) changed: bool,
}

/// Something an agent did, or was refused, with a tool.
pub(super) struct Did {
    pub(super) at: Timestamp,
    pub(super) tool: String,
    pub(super) allowed: bool,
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

impl InUse {
    /// The use of `tool` that `request` of `instance`, one of `agent`'s, makes.
    pub(super) fn of(
        agent: AppId,
        instance: InstanceId,
        tool: &Tool,
        request: &AppRequest,
        called: bool,
        reply: Reply,
    ) -> Self {
        let (kind, meta) = envelope(request);
        Self {
            agent,
            instance,
            request: meta.request_uuid.0.clone(),
            awaits: response_type(kind),
            tool: tool.name.clone(),
            raises: tool.raises(),
            called,
            reply,
        }
    }
}

/// What one of the desk's agents did.
pub(in crate::runtime) enum Happened {
    Joined(AppId, InstanceId),
    Left(AppId, InstanceId),
    /// It made an FDC3 request of this type, which no agent may.
    Denied(AppId, InstanceId, &'static str),
    Refused(Use, Refusal),
    Answered(Reply, Result<Answer, PlatformError>),
    /// It made an FDC3 request that needs the user's approval, which may last.
    Asks(Box<Held>, Wish, bool),
    /// It left while it waited for the user's answer.
    Unanswered(Box<Waiting<Held>>),
    /// A context of an agent's is on its way to an instance.
    Touched(InstanceId, AppId),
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
    /// The trace id that the agent gave the call, if it gave one.
    pub(super) trace: Option<TraceId>,
    pub(super) since: Timestamp,
    /// The visit of the instance that it is part of, or `None` if it had yet to join.
    pub(super) visit: Option<u64>,
    /// The approval that allowed it, or was asked for.
    pub(super) approval: Option<ApprovalId>,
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
    /// What it wants to do, which is `act`.
    pub(super) fn wish(&self, act: Act) -> Wish {
        Wish {
            agent: self.agent.clone(),
            tool: self.tool.clone(),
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

    fn agent(&self) -> Caller<'_> {
        Caller::App(&self.agent, &self.instance)
    }

    fn tool(&self, output_bytes: usize, end: Timestamp) -> ToolUse<'_> {
        ToolUse {
            name: &self.tool,
            input_bytes: self.input_bytes,
            output_bytes,
            took: end.saturating_since(self.since),
            approval: self.approval.as_ref(),
            trace: self.trace,
        }
    }
}

/// Why the use of a tool failed, for its record, which never holds what the agent gave the tool: the
/// errors that are about that quote it.
fn failure(error: &PlatformError) -> Failure<'_> {
    let reason = match error.code {
        ErrorCode::InvalidInput => "the tool cannot take what the agent gave it",
        ErrorCode::NotFound => "the desk has nothing of the name that the agent gave the tool",
        _ => &error.message,
    };
    Failure {
        code: error.code,
        reason,
    }
}

impl AtWork {
    /// How an agent that has `grant` may have `used` the `tool` it names.
    pub(super) fn admit(
        &mut self,
        used: &mut Use,
        grant: &Grant,
        tool: &Tool,
    ) -> Result<Permit, Refusal> {
        used.visit = self.visit(&used.instance);
        let raised = self.waiting.iter().filter(|waits| waits.raises);
        let raised = raised.filter(|waits| waits.agent == used.agent).count();
        let admitted = self
            .calls
            .admit(&used.agent, grant, tool, raised, used.since);
        match admitted {
            Ok(Permit::Go) => self.did(used, true),
            Ok(Permit::Ask { .. }) => {}
            Err(_) => self.did(used, false),
        }
        admitted
    }

    /// The visit of `instance` to the desk now, if it has joined.
    fn visit(&self, instance: &InstanceId) -> Option<u64> {
        self.joined.get(instance).map(|(_, visit)| *visit)
    }

    /// Whether the instance that `used` a tool left the desk since, or loaded its page again.
    pub(super) fn has_left(&self, used: &Use) -> bool {
        self.visit(&used.instance) != used.visit
    }

    /// Whether an instance of `agent` is on the desk.
    pub(super) fn has(&self, agent: &AppId) -> bool {
        self.joined.values().any(|(joined, _)| joined == agent)
    }

    /// Notes for the tray that an agent `used` a tool, or was refused.
    pub(super) fn did(&mut self, used: &Use, allowed: bool) {
        let latest = self.latest.entry(used.agent.clone()).or_default();
        latest.push_front(Did {
            at: used.since,
            tool: used.tool.clone(),
            allowed,
        });
        latest.truncate(Limit::AgentActionsShown.max());
        self.changed = true;
    }

    /// Forgets what a user who signed out allowed, and what agents did for them: the next one's tray
    /// is not to show it.
    pub(super) fn forget_user(&mut self) {
        self.approvals.forget(None);
        self.changed |= !self.latest.is_empty();
        self.latest.clear();
    }

    /// The next request to give the desktop agent again, with the instance that made it.
    pub(super) fn next_decided(&mut self) -> Option<(InstanceId, Box<AppRequest>)> {
        let next = self.decided.iter_mut().find(|decided| !decided.given)?;
        next.given = true;
        Some((next.instance.clone(), next.request.clone()))
    }

    /// What the user answered about `request` of `instance`, if the desktop agent was given it again
    /// and has yet to judge it.
    pub(super) fn take_decided(
        &mut self,
        instance: &InstanceId,
        request: &AppRequest,
    ) -> Option<Decided> {
        let place = self.decided.iter().position(|decided| {
            decided.given && decided.instance == *instance && *decided.request == *request
        })?;
        Some(self.decided.remove(place))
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
        if let Some((agent, _)) = self.joined.get(delivered.to) {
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
        let decided = self.decided.extract_if(.., |d| d.instance == *instance);
        let decided = decided.map(|it| Happened::Answered(it.reply, Err(left.clone())));
        self.happened.extend(ended.chain(decided));
        let unanswered = self
            .approvals
            .take_those(|waiting| waiting.held.used.instance == *instance);
        let unanswered = unanswered.into_iter().map(Box::new);
        self.happened.extend(unanswered.map(Happened::Unanswered));
        match moved {
            Moved::Joins(instance, agent) => {
                self.visits += 1;
                let visit = (agent.clone(), self.visits);
                let known = self.joined.insert(instance.clone(), visit);
                if known.is_none() {
                    self.changed = true;
                    self.happened.push(Happened::Joined(agent, instance));
                }
            }
            Moved::Leaves(instance) => {
                if let Some((agent, _)) = self.joined.remove(&instance) {
                    self.changed = true;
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
        let (called, brings_context) = (used.called, answered.brings_context());
        if let Some(next) = answered.followed_by() {
            next.clone_into(&mut used.awaits);
            self.waiting.push(used);
            return !called;
        }
        let answer = match answered.outcome {
            Err(failed) => Err(to_platform_error(&failed)),
            Ok(brought) if called && brings_context => {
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
