//! The desk's door. An agent's program on the bridge waits there until the user lets it in, and the
//! desktop agent does not know of it before. The first thing that it asks for, other than its tools,
//! has the user asked, and what it sends meanwhile waits in order. MCP clients start their servers as
//! they open, so to ask as a program joins would be to ask about nothing yet.

use std::collections::VecDeque;
use std::mem;

use qordia_agents::{Act, Permit, Program, Refusal, Wish};
use qordia_auth::AuthError;
use qordia_core::{AppId, CoreError, InstanceId, Limit, lock};
use qordia_permissions::Command;
use serde_json::Value;

use super::approving::Held;
use crate::error::{RuntimeError, to_platform_error};
use crate::runtime::Runtime;
use crate::runtime::answers::Reply;
use crate::runtime::bridge::Member;
use crate::runtime::caller::Caller;

/// An agent's program that waits at the door.
pub(super) struct Door {
    pub(super) agent: AppId,
    pub(super) program: Program,
    stage: Stage,
    /// How many things it sent here.
    sent: usize,
    /// Those that the desk has yet to take.
    waiting: VecDeque<Sent>,
}

/// How far a program at the door is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// It asks for nothing.
    Idle,
    /// The user is to be asked about it, once there is room for one more approval.
    Queued,
    /// The user is asked about it.
    Asking,
    /// It may come in.
    Allowed,
    /// The desk takes what it sent.
    Entering,
}

/// What a program sent.
pub(in crate::runtime) enum Sent {
    /// A call, which the reply answers.
    Call(Command, Value, Reply),
    /// An FDC3 message, as JSON.
    Message(String),
    /// It gave up on the call with this id.
    Cancel(String),
}

impl Door {
    pub(super) const fn new(agent: AppId, program: Program) -> Self {
        Self {
            agent,
            program,
            stage: Stage::Idle,
            sent: 0,
            waiting: VecDeque::new(),
        }
    }

    /// Has `sent` wait. Whether the user is to be asked now.
    fn keep(&mut self, sent: Sent) -> Result<bool, CoreError> {
        self.waiting.push_back(sent);
        self.sent += 1;
        Limit::SentAtDoor.check(self.sent)?;
        let first = self.stage == Stage::Idle;
        if first {
            self.stage = Stage::Asking;
        }
        Ok(first)
    }

    /// Whether it asks for nothing now.
    pub(super) fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// Takes out the calls with the id `call_id` that wait: the replies to them. A program that then
    /// waits for nothing asks for nothing. While the desk takes what the program sent, it may have
    /// just taken that call, so giving up on it waits behind the rest.
    pub(super) fn withdraw(&mut self, call_id: &str) -> Result<Vec<Reply>, CoreError> {
        let is = |sent: &Sent| matches!(sent, Sent::Call(_, args, _) if args["callId"] == call_id);
        let (withdrawn, waiting) = mem::take(&mut self.waiting).into_iter().partition(is);
        self.waiting = waiting;
        match self.stage {
            Stage::Queued | Stage::Asking if self.waiting.is_empty() => {
                self.stage = Stage::Idle;
                self.sent = 0;
            }
            Stage::Entering if withdrawn.is_empty() => {
                Limit::SentAtDoor.check(self.sent + 1)?;
                self.sent += 1;
                self.waiting.push_back(Sent::Cancel(call_id.to_owned()));
            }
            _ => {}
        }
        Ok(replies(withdrawn).collect())
    }

    /// The replies to the calls that wait.
    pub(super) fn unanswered(self) -> impl Iterator<Item = Reply> {
        replies(self.waiting)
    }
}

/// The replies to the calls among `sent`.
fn replies(sent: VecDeque<Sent>) -> impl Iterator<Item = Reply> {
    sent.into_iter().filter_map(|sent| match sent {
        Sent::Call(_, _, reply) => Some(reply),
        Sent::Message(_) | Sent::Cancel(_) => None,
    })
}

impl Runtime {
    /// Whether the program `me` waits at the door.
    pub(in crate::runtime) fn at_door(&self, me: &InstanceId) -> bool {
        lock(&self.agents).doors.contains_key(me)
    }

    /// Has the program `me` of `agent`, which runs in `program`, wait at the door.
    pub(in crate::runtime) fn wait_at_door(
        &self,
        me: &InstanceId,
        agent: &AppId,
        program: Program,
    ) {
        let mut work = lock(&self.agents);
        let door = Door::new(agent.clone(), program);
        work.doors.insert(me.clone(), door);
        work.changed = true;
    }

    /// Has `sent` wait with the program `me`, which was at the door, and the user asked to let that in
    /// if they were not yet. One that sends more than [`Limit::SentAtDoor`] is turned away.
    pub(in crate::runtime) fn knock(&self, me: &InstanceId, sent: Sent) {
        let mut work = lock(&self.agents);
        let Some(door) = work.doors.get_mut(me) else {
            drop(work);
            return self.take(me, sent);
        };
        let first = door.keep(sent);
        drop(work);
        match first {
            Ok(false) => {}
            Ok(true) => {
                self.ask_to_enter(me);
                self.let_in();
            }
            Err(error) => self.turn_away(me, &error.into()),
        }
    }

    /// Has the user asked whether the program `me` may come in. A desk with nobody to ask lets it in: it
    /// is no more than an agent that reads there.
    fn ask_to_enter(&self, me: &InstanceId) {
        let work = lock(&self.agents);
        let Some(door) = work.doors.get(me) else {
            return;
        };
        let (agent, program) = (door.agent.clone(), door.program.clone());
        drop(work);
        let admitted = self.admitted();
        let grant = admitted.agents.get(&agent);
        let Some(grant) = grant.filter(|_| !admitted.is_stopped(&agent)) else {
            return self.turn_away(me, &self.absent(&agent));
        };
        let Permit::Ask { lasting } = grant.entering() else {
            return self.allow_in(me);
        };
        let wish = Wish {
            agent,
            tool: None,
            act: Act::Enter(program),
        };
        self.ask_user(Held::Entry(me.clone()), wish, lasting);
    }

    /// Has [`Self::let_in`] let the program `me` in.
    pub(super) fn allow_in(&self, me: &InstanceId) {
        if let Some(door) = lock(&self.agents).doors.get_mut(me) {
            door.stage = Stage::Allowed;
        }
    }

    /// Asks about the programs that wait for that, as far as there is room, and lets in those that may
    /// come in.
    pub(super) fn let_in(&self) {
        for me in self.advance(Stage::Queued, Stage::Asking) {
            self.ask_to_enter(&me);
        }
        for me in self.advance(Stage::Allowed, Stage::Entering) {
            self.enter(&me);
        }
    }

    /// Takes the programs that are at the stage `from` on to the stage `to`.
    fn advance(&self, from: Stage, to: Stage) -> Vec<InstanceId> {
        let mut work = lock(&self.agents);
        let doors = work.doors.iter_mut();
        let there = doors.filter(|(_, door)| door.stage == from);
        let advanced = there.map(|(me, door)| {
            door.stage = to;
            me.clone()
        });
        advanced.collect()
    }

    /// The program `me` joins the desktop agent, which then takes what it sent.
    fn enter(&self, me: &InstanceId) {
        let agent = lock(&self.agents).doors.get(me).map(|it| it.agent.clone());
        let Some(agent) = agent else {
            return;
        };
        if let Err(error) = self.join_agent(me, &agent, Member::App, || {}) {
            self.turn_away(me, &error);
            return self.fdc3_gone(me);
        }
        // What it sends meanwhile waits behind the rest, and the door goes once nothing waits.
        for _ in 0..=Limit::SentAtDoor.max() {
            let mut work = lock(&self.agents);
            let next = work
                .doors
                .get_mut(me)
                .and_then(|door| door.waiting.pop_front());
            let Some(sent) = next else {
                work.doors.remove(me);
                return;
            };
            drop(work);
            self.take(me, sent);
        }
    }

    /// Takes what the program `me` sent.
    fn take(&self, me: &InstanceId, sent: Sent) {
        match sent {
            Sent::Call(command, args, reply) => {
                self.answer_call(&Caller::Bridge(me.clone()), command, &args, reply);
            }
            Sent::Message(json) => {
                // As from one that is in, nothing goes back for a message the agent cannot take.
                if let Err(error) = self.program_message(me, &json) {
                    tracing::debug!(%error, instance = %me, "the desk did not take a message");
                }
            }
            Sent::Cancel(call_id) => self.end_call(me, &call_id),
        }
    }

    /// The user did not let the program `me` in, because of `refused`: it is turned away, unless it gave
    /// up on what it asked for. If they have others to answer about first, it waits until they have. If
    /// they left without an answer, it hears that nobody is there, which is no refusal.
    pub(super) fn refuse_entry(&self, me: &InstanceId, refused: &RuntimeError) {
        let mut work = lock(&self.agents);
        let door = work.doors.get_mut(me).filter(|door| !door.is_idle());
        let Some(door) = door else {
            return;
        };
        let refused = match refused {
            RuntimeError::Refused(Refusal::ApprovalPending) => {
                door.stage = Stage::Queued;
                return;
            }
            RuntimeError::Refused(Refusal::SessionEnded) => &AuthError::NotSignedIn.into(),
            refused => refused,
        };
        drop(work);
        self.turn_away(me, refused);
    }

    /// Turns the program `me` away: the desk takes nothing more from it, `refused` answers its calls,
    /// and its connection ends with that.
    pub(in crate::runtime) fn turn_away(&self, me: &InstanceId, refused: &RuntimeError) {
        let refused = to_platform_error(refused);
        let was_here = self.dismiss(me);
        let mut work = lock(&self.agents);
        let door = work.doors.remove(me);
        work.changed = true;
        drop(work);
        for reply in door.into_iter().flat_map(Door::unanswered) {
            reply(Err(refused.clone()));
        }
        if let Some(bridge) = self.ports.bridge.as_ref().filter(|_| was_here) {
            bridge.disconnect(me, &refused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door(stage: Stage) -> Door {
        let agent = AppId::parse("prices").unwrap();
        Door {
            stage,
            ..Door::new(agent, Program::default())
        }
    }

    #[test]
    fn a_cancel_waits_behind_the_call_that_the_desk_just_took() {
        let mut entering = door(Stage::Entering);
        assert_eq!(entering.withdraw("a").unwrap().len(), 0);
        let waits = entering.waiting.pop_front();
        assert!(matches!(waits, Some(Sent::Cancel(id)) if id == "a"));

        for _ in 1..Limit::SentAtDoor.max() {
            entering.withdraw("a").unwrap();
        }
        entering.withdraw("a").err().unwrap();

        let mut asking = door(Stage::Asking);
        asking.withdraw("a").unwrap();
        assert!(asking.waiting.is_empty(), "the desk took nothing yet");
    }
}
