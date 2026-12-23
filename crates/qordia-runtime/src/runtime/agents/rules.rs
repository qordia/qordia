//! The port through which the desktop agent asks for the rules of the desk's agents.

use std::mem;
use std::sync::Arc;

use qordia_agents::Asked;
use qordia_core::{AppId, Timestamp, lock};
use qordia_fdc3::{Ask, Given, Input, Judge, Outbox, Verdict, response_type};
use qordia_types::manifest_v1::ClipboardReach;

use super::at_work::{Happened, InUse, Moved, Use};
use crate::runtime::Runtime;
use crate::runtime::roles::Admitted;

/// The rules of the desk's agents, as the desktop agent asks for them while it takes one input.
pub(in crate::runtime) struct Rules<'a> {
    /// Its lock on what the agents have in hand is taken only to read or write that, as the desktop
    /// agent is held.
    desk: &'a Runtime,
    admitted: Arc<Admitted>,
    now: Timestamp,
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
        let asked = grant.operation(ask.operation);
        let mut work = lock(&self.desk.agents);
        let called = work.waiting.iter().find(|used| {
            used.called && used.instance == *ask.instance && used.request == ask.request
        });
        if let Some(called) = called {
            // Counted already. A raise may go only to the app whose tool it is.
            return match asked {
                Asked::Tool(tool) if tool.name == called.tool => Verdict::Allow,
                _ => Verdict::Refuse,
            };
        }
        let (agent, instance) = (agent.clone(), ask.instance.clone());
        match asked {
            Asked::Own => Verdict::Allow,
            Asked::Never => {
                work.deny(&agent, self.now);
                let denied = Happened::Denied(agent, instance, ask.kind);
                work.happened.push(denied);
                Verdict::Refuse
            }
            Asked::Tool(tool) => {
                let used = Use {
                    agent: agent.clone(),
                    instance: instance.clone(),
                    tool: tool.name.clone(),
                    input_bytes: self.message_bytes,
                    since: self.now,
                };
                if let Err(refusal) = work.admit(&used, grant, tool) {
                    work.happened.push(Happened::Refused(used, refusal));
                    return Verdict::Refuse;
                }
                work.waiting.push(InUse {
                    agent,
                    instance,
                    request: ask.request.to_owned(),
                    awaits: response_type(ask.kind),
                    tool: tool.name.clone(),
                    raises: tool.raises(),
                    called: false,
                    reply: used.recorded(&self.desk.ports, Box::new(drop)),
                });
                Verdict::Allow
            }
        }
    }

    fn gives(&self, to: &str, given: Given<'_>) -> bool {
        let grant = self.admitted.agents.get(to);
        grant.is_none_or(|grant| grant.may_have(given, |source| self.reach(source)))
    }
}

impl Rules<'_> {
    /// Where the user may paste what they copy in the app or module `source`. `None` when the desk
    /// has no such app for its user.
    fn reach(&self, source: &str) -> Option<ClipboardReach> {
        let source = AppId::parse(source).ok()?;
        let whose = self.desk.member(&source)?;
        Some(self.desk.protection_of(whose).clipboard)
    }

    /// What the desk's agents did with one input: what they asked for, who joined or left, and in
    /// `outbox` the contexts that go to them and the answers to their tools. It takes out the
    /// answers that no instance asked for.
    pub(in crate::runtime) fn settle(self, outbox: &mut Outbox) -> Vec<Happened> {
        if self.admitted.agents.is_empty() {
            return Vec::new();
        }
        let mut work = lock(&self.desk.agents);
        let is_agent = |moved: &Moved| match moved {
            Moved::Joins(_, app) => self.admitted.agents.contains_key(app),
            Moved::Leaves(instance) => work.joined.contains_key(instance),
        };
        if let Some(moved) = self.moved.filter(is_agent) {
            work.moved(moved);
        }
        outbox.delivered().for_each(|it| work.received(&it));
        outbox.keep_responses(|to, response| work.answered(to, response));
        mem::take(&mut work.happened)
    }
}

impl Runtime {
    /// The rules of the desk's agents for one `input` to the desktop agent, at `now`.
    pub(in crate::runtime) fn agent_rules<'a>(
        &'a self,
        now: Timestamp,
        input: &Input<'a>,
    ) -> Rules<'a> {
        Rules {
            desk: self,
            admitted: self.admitted(),
            now,
            message_bytes: match input {
                Input::Message { json, .. } => json.len(),
                _ => 0,
            },
            moved: Moved::by(input),
        }
    }
}
