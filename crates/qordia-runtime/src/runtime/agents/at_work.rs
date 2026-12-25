//! What the desk's agents have in hand: their calls in the last minute, the tools that wait for the
//! desktop agent's answer or the user's, and what they did last.

use std::collections::{BTreeMap, VecDeque};

use qordia_agents::{Approvals, Calls, Grant, Permit, Program, Refusal, Tool, Waiting, Wish};
use qordia_core::{AppId, ApprovalId, InstanceId, Limit, Timestamp};
use qordia_fdc3::{Answered, Delivered, Input, envelope, response_type};
use qordia_types::PlatformError;
use qordia_types::agent_tool_v1::ToolContext;
use qordia_types::fdc3::{AgentResponse, AppRequest};

use super::approving::{Decided, Held, Next};
use super::entering::Door;
use super::exchanges::{About, Exchange, Exchanges};
use super::uses::Use;
use crate::error::{RuntimeError, to_platform_error};
use crate::outbound::OutboundId;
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
    /// The agents' programs that the user has yet to let in.
    pub(super) doors: BTreeMap<InstanceId, Door>,
    /// The tools in use through the desktop agent, which has yet to answer.
    pub(super) waiting: Vec<InUse>,
    /// The approvals that wait for the user, and what they allowed until they sign out.
    pub(super) approvals: Approvals<Held>,
    /// What agents have under way with models and MCP servers.
    pub(super) exchanges: Exchanges,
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
    /// It joined, from this program if it came by the door.
    Joined(AppId, InstanceId, Option<Program>),
    Left(AppId, InstanceId),
    /// It made an FDC3 request of this type, which no agent may.
    Denied(AppId, InstanceId, &'static str),
    Refused(Use, Refusal),
    Answered(Reply, Result<Answer, PlatformError>),
    /// It made an FDC3 request that needs the user's approval, which may last.
    Asks(Box<Held>, Wish, bool),
    /// It left while it waited for the user's answer.
    Unanswered(Box<Waiting<Held>>),
    /// It left while it had this under way with a model or an MCP server.
    Cut(OutboundId, Box<Exchange>),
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
    pub(super) fn visit(&self, instance: &InstanceId) -> Option<u64> {
        self.joined.get(instance).map(|(_, visit)| *visit)
    }

    /// The visit of `instance`, which may ask for something outside the desk only during one: what it has
    /// under way ends with that.
    pub(super) fn joined_visit(&self, instance: &InstanceId) -> Result<u64, RuntimeError> {
        self.visit(instance).ok_or(RuntimeError::NotJoined)
    }

    /// Whether what `held` is about has gone: the instance that uses a tool left the desk since, or
    /// loaded its page again, or the program left the door or asks for nothing any more.
    pub(super) fn has_left(&self, held: &Held) -> bool {
        match held {
            Held::Use(used, _) => self.visit(&used.instance) != used.visit,
            Held::Entry(me) => self.doors.get(me).is_none_or(Door::is_idle),
        }
    }

    /// Notes for the record of `held` that the user is asked, or was, in the approval `id`.
    pub(super) fn approve_in(&mut self, held: &mut Held, id: ApprovalId) {
        let Held::Use(used, next) = held else {
            return;
        };
        used.approval = Some(id);
        if let Next::Outside(outside, _) = next
            && let Some(exchange) = self.exchanges.get(*outside)
        {
            exchange.about = About::Tool(used.clone());
        }
    }

    /// Whether an instance of `agent` is on the desk or at its door.
    pub(super) fn has(&self, agent: &AppId) -> bool {
        let mut at_door = self.doors.values().map(|door| &door.agent);
        let mut joined = self.joined.values().map(|(joined, _)| joined);
        joined.any(|joined| joined == agent) || at_door.any(|waits| waits == agent)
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

    /// Counts a request that `agent` makes through the gateway at `now`, if it may make one more.
    pub(super) fn request(&mut self, agent: &AppId, now: Timestamp) -> Result<(), Refusal> {
        self.calls.request(agent, now)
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
        let ended = |reply| Happened::Answered(reply, Err(left.clone()));
        let used = self.waiting.extract_if(.., |u| u.instance == *instance);
        let decided = self.decided.extract_if(.., |d| d.instance == *instance);
        let replies = used.map(|it| it.reply).chain(decided.map(|it| it.reply));
        self.happened.extend(replies.map(ended));
        let unanswered = self
            .approvals
            .take_those(|waiting| waiting.held.instance() == instance);
        let unanswered = unanswered.into_iter().map(Box::new);
        self.happened.extend(unanswered.map(Happened::Unanswered));
        let cut = self.exchanges.take_those(|call| call.instance == *instance);
        let cut = cut
            .into_iter()
            .map(|(id, it)| Happened::Cut(id, Box::new(it)));
        self.happened.extend(cut);
        match moved {
            Moved::Joins(instance, agent) => {
                self.visits += 1;
                let visit = (agent.clone(), self.visits);
                let known = self.joined.insert(instance.clone(), visit);
                if known.is_none() {
                    self.changed = true;
                    let door = self.doors.get(&instance);
                    let program = door.map(|door| door.program.clone());
                    self.happened
                        .push(Happened::Joined(agent, instance, program));
                }
            }
            Moved::Leaves(instance) => {
                if let Some(door) = self.doors.remove(&instance) {
                    self.changed = true;
                    self.happened.extend(door.unanswered().map(ended));
                }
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
