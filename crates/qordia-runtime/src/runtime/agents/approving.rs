//! Asking the user to approve what an agent does, and going on with their answer. An approval waits
//! for [`APPROVAL_WAIT`] at most, and anything but a yes from the signed-in user refuses it.

use qordia_agents::{APPROVAL_WAIT, Act, Grant, Program, Refusal, Waiting, Wish};
use qordia_audit::{AgentEvent, Asking, Caller as Audited, Event};
use qordia_auth::AuthError;
use qordia_core::{ApprovalId, InstanceId, Limit, lock};
use qordia_types::PlatformError;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditProgram};
use qordia_types::fdc3::AppRequest;
use qordia_windows::ApprovalText;
use qordia_workspace::Key;
use serde_json::{Map, Value, json};

use super::planning::Plan;
use super::uses::Use;
use crate::error::{RuntimeError, to_platform_error};
use crate::outbound::OutboundId;
use crate::runtime::Runtime;
use crate::runtime::answers::Reply;

/// What waits for the user's answer.
pub(in crate::runtime) enum Held {
    /// A use of a tool, and what goes on.
    Use(Box<Use>, Next),
    /// An agent's program at the door.
    Entry(InstanceId),
}

impl Held {
    /// The instance that waits.
    pub(super) const fn instance(&self) -> &InstanceId {
        match self {
            Self::Use(used, _) => &used.instance,
            Self::Entry(me) => me,
        }
    }
}

/// What goes on with the user's answer to a use of a tool.
pub(in crate::runtime) enum Next {
    /// The agent's call, which `reply` answers.
    Call { plan: Plan, reply: Reply },
    /// The agent's FDC3 request, which the desktop agent is given again.
    Request(Box<AppRequest>),
    /// The agent's request to an MCP server, whose exchange is open, and what it gives the tool.
    Outside(OutboundId, Map<String, Value>),
}

/// An FDC3 request that the user has answered about, until the desktop agent has judged it again.
pub(super) struct Decided {
    pub(super) instance: InstanceId,
    pub(super) request: Box<AppRequest>,
    /// The tool, and what the user was asked about.
    pub(super) tool: String,
    pub(super) act: Act,
    /// Why it is refused, or `None` if it is allowed.
    pub(super) refused: Option<PlatformError>,
    /// Whether the desktop agent was given it again. It may take a while to judge it, behind a
    /// broadcast that it holds.
    pub(super) given: bool,
    /// Records the use.
    pub(super) reply: Reply,
}

impl Runtime {
    /// Has the user asked about the call `plan` of the agent that has `grant`, which is a use of a tool,
    /// as [`Self::ask_user`].
    pub(super) fn ask_for(
        &self,
        grant: &Grant,
        used: Use,
        plan: Plan,
        lasting: bool,
        reply: Reply,
    ) {
        let act = match self.act_of(grant, &plan) {
            Ok(act) => act,
            Err(refused) => return used.recorded(&self.ports, reply)(Err(refused)),
        };
        let wish = used.wish(act);
        let next = Next::Call { plan, reply };
        self.ask_user(Held::Use(Box::new(used), next), wish, lasting);
    }

    /// What `plan` does for the agent that has `grant`, for the user to approve.
    fn act_of(&self, grant: &Grant, plan: &Plan) -> Result<Act, PlatformError> {
        let act = plan.act(grant).map_err(RuntimeError::from);
        let act = act.and_then(|act| self.replacing(act));
        act.map_err(|error| to_platform_error(&error))
    }

    /// `act`, or that it replaces the workspace which the user has of the name it saves one under.
    fn replacing(&self, act: Act) -> Result<Act, RuntimeError> {
        let Act::Save(name) = act else {
            return Ok(act);
        };
        let has = self.layouts(self.user()?).own(&Key::parse(&name)?)?;
        Ok(if has.is_some() {
            Act::Replace(name)
        } else {
            Act::Save(name)
        })
    }

    /// Has the user asked whether `held` may do what it `wish`es, unless they allowed that until they
    /// sign out, which `lasting` says they may.
    pub(super) fn ask_user(&self, mut held: Held, wish: Wish, lasting: bool) {
        let lasting = lasting && wish.act.scope().is_some();
        let here = self.viewer().is_ok();
        let allowed = lock(&self.agents)
            .approvals
            .before_asking(&wish, lasting, here);
        match allowed {
            Ok(Some(id)) => {
                lock(&self.agents).approve_in(&mut held, id);
                self.go_on(held, wish.act);
            }
            Ok(None) => match self.approval_text(&wish, &held, lasting) {
                Ok(text) => self.show_approval(held, wish, lasting, &text),
                Err(error) => self.turn_down(held, wish.act, &error),
            },
            Err(refusal) => self.turn_down(held, wish.act, &refusal.into()),
        }
    }

    /// Shows the user the approval that `held` waits for, if its agent is still there and there is
    /// room for one more.
    fn show_approval(&self, mut held: Held, wish: Wish, lasting: bool, text: &ApprovalText) {
        let Some(approver) = &self.ports.approver else {
            return self.turn_down(held, wish.act, &Refusal::NeedsApproval.into());
        };
        let mut work = lock(&self.agents);
        let may = if work.has_left(&held) {
            Err(RuntimeError::AgentLeft)
        } else {
            let room = work.approvals.check_room(&wish.agent);
            room.map_err(RuntimeError::from)
        };
        if let Err(refused) = may {
            drop(work);
            return self.turn_down(held, wish.act, &refused);
        }
        let id = ApprovalId::generate(&*self.ports.ids);
        work.approve_in(&mut held, id.clone());
        // Before anyone can answer it, so that its records are in order.
        self.record_approval(&id, &held, &wish, None);
        work.approvals.wait(Waiting {
            id: id.clone(),
            wish,
            lasting,
            since: self.ports.clock.now(),
            held,
        });
        drop(work);
        approver.show(&id, text);
        let waits = lock(&self.agents)
            .approvals
            .waiting()
            .iter()
            .any(|w| w.id == id);
        if waits {
            self.ports.notifier.notify(&text.title, &text.wants);
        } else {
            // It ended before there was a window to close.
            approver.close(&id);
        }
    }

    /// The user answers the approval `id`, or its window closed or could not show. Only the first
    /// answer counts. Only the host's window of the approval may call this.
    pub fn answer_approval(&self, id: &ApprovalId, answer: ApprovalAnswer) {
        let waiting = lock(&self.agents).approvals.take(id);
        if let Some(waiting) = waiting {
            self.conclude(waiting, answer);
            self.follow_answers();
        }
    }

    /// Ends the approvals that waited too long, and all of them once the user has gone. What they
    /// allowed ends as they sign out. Nobody holds the agent or the broker when they call this.
    pub(in crate::runtime) fn check_approvals(&self) {
        let (now, here) = (self.ports.clock.now(), self.viewer().is_ok());
        self.end_approvals(ApprovalAnswer::SessionEnded, |_| !here);
        let gone = self.gone_agents();
        self.end_approvals(ApprovalAnswer::AgentLeft, |waiting| {
            gone.contains(waiting.held.instance())
        });
        self.end_approvals(ApprovalAnswer::TimedOut, |waiting| {
            now.saturating_since(waiting.since) >= APPROVAL_WAIT
        });
        if self.owner().is_none() {
            lock(&self.agents).forget_user();
            self.end_exchanges(&AuthError::NotSignedIn.into(), |_| true);
        }
    }

    /// The agents' instances that wait for the user and are no longer on their desk.
    fn gone_agents(&self) -> Vec<InstanceId> {
        let work = lock(&self.agents);
        let waiting = work.approvals.waiting().iter();
        let mut gone: Vec<_> = waiting.map(|it| it.held.instance().clone()).collect();
        drop(work);
        let admitted = self.admitted();
        gone.retain(|me| {
            self.asker(me, &admitted)
                .is_none_or(|by| !admitted.has(by.app))
        });
        gone
    }

    /// Answers `answer` to each approval that `picks` accepts.
    pub(super) fn end_approvals(
        &self,
        answer: ApprovalAnswer,
        picks: impl Fn(&Waiting<Held>) -> bool,
    ) {
        let ended = lock(&self.agents).approvals.take_those(picks);
        for waiting in ended {
            self.conclude(waiting, answer);
        }
        self.follow_answers();
    }

    /// Goes on with the user's `answer` to what waited. An FDC3 request, and a program that may come in,
    /// then wait for [`Self::follow_answers`].
    pub(super) fn conclude(&self, waiting: Waiting<Held>, answer: ApprovalAnswer) {
        let Waiting {
            id,
            wish,
            lasting,
            held,
            ..
        } = waiting;
        if let Some(approver) = &self.ports.approver {
            approver.close(&id);
        }
        let answer = match answer {
            // Not one that its window offers.
            ApprovalAnswer::AllowedUntilSignOut if !lasting => ApprovalAnswer::Failed,
            ApprovalAnswer::AllowedOnce | ApprovalAnswer::AllowedUntilSignOut
                if self.viewer().is_err() =>
            {
                ApprovalAnswer::SessionEnded
            }
            answer => answer,
        };
        self.record_approval(&id, &held, &wish, Some(answer));
        if let Some(refused) = refusal(answer) {
            return self.turn_down(held, wish.act, &refused);
        }
        if answer == ApprovalAnswer::AllowedUntilSignOut {
            lock(&self.agents).approvals.stand(wish.clone(), id);
        }
        self.go_on(held, wish.act);
    }

    /// Goes on with `held`, which the user allows to do `act`.
    fn go_on(&self, held: Held, act: Act) {
        let (used, next) = match held {
            Held::Use(used, next) => (*used, next),
            Held::Entry(me) => return self.allow_in(&me),
        };
        lock(&self.agents).did(&used, true);
        match next {
            Next::Call { plan, reply } => self.call_allowed(used, &act, plan, reply),
            Next::Request(request) => self.decide(used, act, request, None),
            Next::Outside(id, _) => self.outside_allowed(&used, id),
        }
    }

    /// Carries out the call `plan`, which the user allows to do `act`, unless its agent has left or
    /// may not use the tool any more, or it would do something else by now.
    fn call_allowed(&self, used: Use, act: &Act, plan: Plan, reply: Reply) {
        let (admitted, me) = (self.admitted(), used.instance.clone());
        let allowed = self.still(&me, &used.tool, &admitted);
        let reply = used.recorded(&self.ports, reply);
        let Some((asker, tool)) = allowed else {
            return reply(Err(to_platform_error(&RuntimeError::AgentLeft)));
        };
        if self.act_of(asker.grant, &plan).is_ok_and(|now| now == *act) {
            self.carry_out(asker, tool, plan, reply);
        } else {
            reply(Err(to_platform_error(&Refusal::NeedsApproval)));
        }
    }

    /// Answers `held` that it may not do `act`, as `refused` says.
    fn turn_down(&self, held: Held, act: Act, refused: &RuntimeError) {
        let (used, next) = match held {
            Held::Use(used, next) => (*used, next),
            Held::Entry(me) => return self.refuse_entry(&me, refused),
        };
        let refused = to_platform_error(refused);
        lock(&self.agents).did(&used, false);
        match next {
            Next::Call { reply, .. } => used.recorded(&self.ports, reply)(Err(refused)),
            Next::Outside(id, _) => self.end_exchange(id, Err(refused)),
            Next::Request(request) => self.decide(used, act, request, Some(refused)),
        }
    }

    /// Has the desktop agent judge the request of `used` again, soon.
    fn decide(
        &self,
        used: Use,
        act: Act,
        request: Box<AppRequest>,
        refused: Option<PlatformError>,
    ) {
        let (instance, tool) = (used.instance.clone(), used.tool.clone());
        lock(&self.agents).decided.push(Decided {
            instance,
            request,
            tool,
            act,
            refused,
            given: false,
            reply: used.recorded(&self.ports, Box::new(drop)),
        });
    }

    /// Lets in the programs that the user allowed, and gives the desktop agent the requests again that
    /// they answered about.
    pub(super) fn follow_answers(&self) {
        self.let_in();
        self.give_again();
    }

    /// Gives the desktop agent the requests again that the user has answered about: its judge then
    /// lets each through or refuses it, as they said.
    fn give_again(&self) {
        for _ in 0..Limit::AgentCallsPerMinute.max() {
            let next = lock(&self.agents).next_decided();
            let Some((instance, request)) = next else {
                return;
            };
            let Err(error) = self.post(&instance, &json!(request).to_string()) else {
                continue;
            };
            let unjudged = lock(&self.agents).take_decided(&instance, &request);
            if let Some(decided) = unjudged {
                (decided.reply)(Err(to_platform_error(&error)));
            }
        }
    }

    /// Records that the user was asked for the approval `id`, or how it was answered.
    fn record_approval(
        &self,
        id: &ApprovalId,
        held: &Held,
        wish: &Wish,
        answer: Option<ApprovalAnswer>,
    ) {
        let program = wish.act.program().and_then(audited);
        let asking = Asking {
            id,
            agent: Audited::App(&wish.agent, held.instance()),
            tool: wish.tool.as_deref(),
            program: program.as_ref(),
        };
        let event = match answer {
            None => AgentEvent::Asked(asking),
            Some(answer) => AgentEvent::Answered(asking, answer),
        };
        self.ports.audit.record(&Event::Agent(event));
    }
}

/// `program` as audit records have it, if the desk knows anything of it.
pub(super) fn audited(program: &Program) -> Option<AuditProgram> {
    let Program { path, through } = program.clone();
    let known = path.is_some() || through.is_some();
    known.then_some(AuditProgram { path, through })
}

/// Why `answer` refuses what an agent wants, unless it allows it.
fn refusal(answer: ApprovalAnswer) -> Option<RuntimeError> {
    let refusal = match answer {
        ApprovalAnswer::AllowedOnce | ApprovalAnswer::AllowedUntilSignOut => return None,
        ApprovalAnswer::AgentLeft => return Some(RuntimeError::AgentLeft),
        ApprovalAnswer::Denied => Refusal::Denied,
        ApprovalAnswer::TimedOut => Refusal::NoAnswer,
        ApprovalAnswer::Closed => Refusal::Closed,
        ApprovalAnswer::SessionEnded => Refusal::SessionEnded,
        ApprovalAnswer::AgentStopped => Refusal::Stopped,
        ApprovalAnswer::Withdrawn => Refusal::Withdrawn,
        ApprovalAnswer::Failed => Refusal::NeedsApproval,
    };
    Some(refusal.into())
}
