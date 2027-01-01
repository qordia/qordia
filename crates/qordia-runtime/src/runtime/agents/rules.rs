//! The port through which the desktop agent asks for the rules of the desk's agents.

use std::mem;
use std::sync::Arc;

use qordia_agents::{Asked, Grant, Permit, Refusal, Tool};
use qordia_core::{AppId, Timestamp, lock};
use qordia_fdc3::{Ask, Given, Input, Judge, Outbox, Verdict, envelope};
use qordia_types::manifest_v1::ClipboardReach;

use super::approving::{Decided, Held, Next};
use super::at_work::{AtWork, Happened, InUse, Moved};
use super::uses::Use;
use crate::error::to_platform_error;
use crate::runtime::Runtime;
use crate::runtime::roles::Admitted;

/// The rules of the desk's agents, as the desktop agent asks for them while it takes one input.
pub(in crate::runtime) struct Rules<'a> {
    /// Its lock on what the agents have in hand is taken only to read or write that, as the desktop
    /// agent is held.
    desk: &'a Runtime,
    admitted: Arc<Admitted>,
    now: Timestamp,
    /// Whether the user is there, whose approvals hold until they sign out.
    here: bool,
    /// The bytes of the message the desktop agent takes, if the input is one.
    message_bytes: usize,
    /// The instance that the input has join or leave, if it does.
    moved: Option<Moved>,
}

impl Judge for Rules<'_> {
    fn asks(&self, ask: Ask<'_>) -> Verdict {
        let Some((agent, grant)) = self.admitted.agents.get_key_value(ask.app) else {
            return Verdict::Allow;
        };
        let asked = grant.request(ask.request, ask.to);
        let (kind, meta) = envelope(ask.request);
        let mut work = lock(&self.desk.agents);
        let called = work.waiting.iter().find(|used| {
            used.called && used.instance == *ask.instance && used.request == meta.request_uuid.0
        });
        if let Some(called) = called {
            // Judged already, and approved if need be. A raise may go only to the app whose tool it
            // is.
            return match asked {
                Asked::Tool(tool) if tool.name == called.tool => Verdict::Allow,
                _ => Verdict::Refuse,
            };
        }
        if let Some(decided) = work.take_decided(ask.instance, ask.request) {
            let tool = grant.usable(&decided.tool);
            let same = tool.filter(|tool| {
                decided.refused.is_none()
                    && matches!(asked, Asked::Tool(asked) if asked.name == tool.name)
                    && grant.act_of_request(ask.request, ask.to).as_ref() == Ok(&decided.act)
            });
            return follow(&mut work, agent, decided, same, &ask);
        }
        match asked {
            Asked::Own => Verdict::Allow,
            Asked::Never => {
                work.deny(agent, self.now);
                let denied = Happened::Denied(agent.clone(), ask.instance.clone(), kind);
                work.happened.push(denied);
                Verdict::Refuse
            }
            Asked::Tool(tool) => {
                let mut used = Use {
                    agent: agent.clone(),
                    instance: ask.instance.clone(),
                    tool: tool.name.clone(),
                    input_bytes: self.message_bytes,
                    trace: None,
                    since: self.now,
                    call: None,
                    visit: None,
                    approval: None,
                };
                match work.admit(&mut used, grant, tool) {
                    Ok(Permit::Go) => self.go(&mut work, used, tool, &ask),
                    Ok(Permit::Ask { lasting }) => {
                        self.hold(&mut work, grant, used, tool, &ask, lasting)
                    }
                    Err(refusal) => refuse(&mut work, used, refusal),
                }
            }
        }
    }

    fn gives(&self, to: &str, given: Given<'_>) -> bool {
        let grant = self.admitted.agents.get(to);
        grant.is_none_or(|grant| grant.may_have(given, |source| self.reach(source)))
    }
}

impl Rules<'_> {
    /// Lets the desktop agent answer `ask`, which has `used` the `tool`.
    fn go(&self, work: &mut AtWork, used: Use, tool: &Tool, ask: &Ask<'_>) -> Verdict {
        let agent = used.agent.clone();
        let reply = used.recorded(&self.desk.ports, Box::new(drop));
        let instance = ask.instance.clone();
        work.waiting
            .push(InUse::of(agent, instance, tool, ask.request, false, reply));
        Verdict::Allow
    }

    /// Has the user asked about `ask` of the agent that has `grant`, once the desktop agent is free,
    /// unless they allowed it until they sign out, which `lasting` says they may.
    fn hold(
        &self,
        work: &mut AtWork,
        grant: &Grant,
        mut used: Use,
        tool: &Tool,
        ask: &Ask<'_>,
        lasting: bool,
    ) -> Verdict {
        let act = match grant.act_of_request(ask.request, ask.to) {
            Ok(act) => act,
            Err(refusal) => {
                work.did(&used, false);
                return refuse(work, used, refusal);
            }
        };
        let wish = used.wish(act);
        match work.approvals.before_asking(&wish, lasting, self.here) {
            Ok(Some(id)) => {
                used.approval = Some(id);
                work.did(&used, true);
                self.go(work, used, tool, ask)
            }
            Ok(None) => {
                let next = Next::Request(Box::new(ask.request.clone()));
                let held = Box::new(Held::Use(Box::new(used), next));
                work.happened.push(Happened::Asks(held, wish, lasting));
                Verdict::Hold
            }
            Err(refusal) => {
                work.did(&used, false);
                refuse(work, used, refusal)
            }
        }
    }

    /// Where the user may paste what they copy in the app or module `source`. `None` when the desk
    /// has no such app for its user.
    fn reach(&self, source: &str) -> Option<ClipboardReach> {
        let source = AppId::parse(source).ok()?;
        let whose = self.desk.member(&source)?;
        Some(self.desk.protection_of(whose).clipboard)
    }

    /// What the desk's agents did with one input: what they asked for, who joined or left, and in
    /// `outbox` the contexts that go to them and from them, and the answers to their tools. It takes
    /// out the answers that no instance asked for.
    pub(in crate::runtime) fn settle(self, outbox: &mut Outbox) -> Vec<Happened> {
        if self.admitted.agents.is_empty() {
            return Vec::new();
        }
        let mut work = lock(&self.desk.agents);
        let concerns = |moved: &Moved| match moved {
            Moved::Joins(_, app) => self.admitted.agents.contains_key(app),
            // One that never joined may wait for an approval.
            Moved::Leaves(_) => true,
        };
        if let Some(moved) = self.moved.filter(concerns) {
            work.moved(moved);
        }
        outbox.delivered().for_each(|it| {
            work.received(&it);
            let source = AppId::parse(&it.metadata.source.app_id).ok();
            let agent = source.filter(|app| self.admitted.agents.contains_key(app));
            if let Some(agent) = agent {
                work.happened.push(Happened::Touched(it.to.clone(), agent));
            }
        });
        outbox.keep_responses(|to, response| work.answered(to, response));
        mem::take(&mut work.happened)
    }
}

/// Does as the user `decided` about `ask` of `agent`, if the tool it uses and what it does are still
/// the `same` that they were asked about.
fn follow(
    work: &mut AtWork,
    agent: &AppId,
    decided: Decided,
    same: Option<&Tool>,
    ask: &Ask<'_>,
) -> Verdict {
    let Decided { refused, reply, .. } = decided;
    let changed = || to_platform_error(&Refusal::NeedsApproval);
    match (refused, same) {
        (None, Some(tool)) => {
            let (agent, instance) = (agent.clone(), ask.instance.clone());
            work.waiting
                .push(InUse::of(agent, instance, tool, ask.request, false, reply));
            Verdict::Allow
        }
        (refused, _) => {
            let error = refused.unwrap_or_else(changed);
            work.happened.push(Happened::Answered(reply, Err(error)));
            Verdict::Refuse
        }
    }
}

fn refuse(work: &mut AtWork, used: Use, refusal: Refusal) -> Verdict {
    work.happened.push(Happened::Refused(used, refusal));
    Verdict::Refuse
}

impl Runtime {
    /// The rules of the desk's agents for one `input` to the desktop agent, at `now`.
    pub(in crate::runtime) fn agent_rules<'a>(
        &'a self,
        now: Timestamp,
        input: &Input<'a>,
    ) -> Rules<'a> {
        let admitted = self.admitted();
        Rules {
            desk: self,
            now,
            here: !admitted.agents.is_empty() && self.viewer().is_ok(),
            admitted,
            message_bytes: match input {
                Input::Message { json, .. } => json.len(),
                _ => 0,
            },
            moved: Moved::by(input),
        }
    }
}
