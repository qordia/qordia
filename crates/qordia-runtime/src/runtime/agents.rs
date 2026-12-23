//! The desk's agents: the apps whose manifest entry has an `agent` section. What one asks for is
//! judged here by the rules of `qordia-agents`, whichever way it asks: a platform call before it
//! runs, and an FDC3 request as the desktop agent answers it. Each use of a tool has an audit
//! record, made as its answer leaves.

mod at_work;
mod rules;
mod tool_calls;

use std::mem;

use qordia_agents::{Asked, Grant, Refusal, Tool};
use qordia_audit::{AgentEvent, Caller as Audited, Event, Received};
use qordia_core::{AppId, InstanceId, json_length, lock};
use qordia_manifest::App;
use qordia_permissions::{Command, Principal};
use serde_json::Value;

pub(super) use self::at_work::AtWork;
use self::at_work::{Happened, Use};
use super::Runtime;
use super::answers::{Answer, Reply};
use super::calls::Caller;
use super::roles::Admitted;
use crate::error::{RuntimeError, to_platform_error};

/// One of the desk's agents that asks for something.
#[derive(Clone, Copy)]
struct Asker<'a> {
    me: &'a InstanceId,
    app: &'a App,
    grant: &'a Grant,
}

impl Runtime {
    /// Answers and records what the desk's agents did while the desktop agent was held, once it is
    /// free.
    pub(super) fn tell_of_agents(&self, happened: Vec<Happened>) {
        let audit = &self.ports.audit;
        for what in happened {
            match what {
                Happened::Joined(agent, instance) => {
                    let agent = Audited::App(&agent, &instance);
                    audit.record(&Event::Agent(AgentEvent::Connected(agent)));
                }
                Happened::Left(agent, instance) => {
                    let agent = Audited::App(&agent, &instance);
                    audit.record(&Event::Agent(AgentEvent::Stopped(agent)));
                }
                Happened::Denied(agent, instance, request) => {
                    self.record_denied(Audited::App(&agent, &instance), request);
                }
                Happened::Refused(used, refusal) => used.refused(audit, refusal),
                Happened::Answered(reply, answer) => reply(answer),
                Happened::Received {
                    agent,
                    instance,
                    context_type,
                    channel,
                    from,
                } => audit.record(&Event::Agent(AgentEvent::Received {
                    agent: Audited::App(&agent, &instance),
                    context: Received {
                        context_type: &context_type,
                        channel: channel.as_deref(),
                        from: &from,
                    },
                })),
            }
        }
    }

    /// Ends the tools that agents still use as the desk ends, so that each has its record.
    pub(super) fn end_agents(&self) {
        let ended = mem::take(&mut lock(&self.agents).waiting);
        for used in ended {
            (used.reply)(Err(to_platform_error(&RuntimeError::AgentLeft)));
        }
    }

    /// Whether `who` may hear of the windows of `app`: an agent, only of its own, or of all as
    /// `list_windows` gives them.
    pub(super) fn may_hear_of(&self, who: Principal<'_>, app: &AppId) -> bool {
        let Principal::App(who) = who else {
            return true;
        };
        let admitted = self.admitted();
        let grant = admitted.agents.get(&who.id);
        who.id == *app || grant.is_none_or(Grant::may_see_windows)
    }

    /// Judges the call of `command` by `caller` if it is one of the desk's agents. Gives the reply
    /// back for a call that goes on, and answers any other.
    pub(super) fn judged(
        &self,
        caller: &Caller,
        command: Command,
        args: &Value,
        reply: Reply,
    ) -> Option<Reply> {
        let admitted = self.admitted();
        let Some(by) = self.asker(caller, &admitted) else {
            return Some(reply);
        };
        let Asker { me, grant, .. } = by;
        let asked = match command {
            Command::ListTools => {
                reply(Ok(Answer::Tools(grant.tools())));
                return None;
            }
            Command::CallTool => {
                self.call_tool(by, args, reply);
                return None;
            }
            command => grant.command(command, is_about_others(me, args)),
        };
        match asked {
            Asked::Own => Some(reply),
            Asked::Never => {
                self.deny(by, command, reply);
                None
            }
            Asked::Tool(tool) => self.admit(by, tool, json_length(args), reply),
        }
    }

    /// `caller` as one of the desk's agents, if it is one.
    fn asker<'a>(&'a self, caller: &'a Caller, admitted: &'a Admitted) -> Option<Asker<'a>> {
        let me = caller.instance().filter(|_| !admitted.agents.is_empty())?;
        let Ok(Principal::App(app)) = self.whose(me) else {
            return None;
        };
        let grant = admitted.agents.get(&app.id)?;
        Some(Asker { me, app, grant })
    }

    /// Has `asker` use `tool` with `input_bytes` of input, if it may: gives back `reply`, which
    /// records the use. Otherwise it answers.
    fn admit(
        &self,
        asker: Asker<'_>,
        tool: &Tool,
        input_bytes: usize,
        reply: Reply,
    ) -> Option<Reply> {
        let used = Use {
            agent: asker.app.id.clone(),
            instance: asker.me.clone(),
            tool: tool.name.clone(),
            input_bytes,
            since: self.ports.clock.now(),
        };
        let admitted = lock(&self.agents).admit(&used, asker.grant, tool);
        match admitted {
            Ok(()) => Some(used.recorded(&self.ports, reply)),
            Err(refusal) => {
                used.refused(&self.ports.audit, refusal);
                reply(Err(to_platform_error(&refusal)));
                None
            }
        }
    }

    /// Refuses `asker` a call of `command` that no agent may make.
    fn deny(&self, asker: Asker<'_>, command: Command, reply: Reply) {
        let now = self.ports.clock.now();
        lock(&self.agents).deny(&asker.app.id, now);
        self.record_denied(Audited::App(&asker.app.id, asker.me), command.name());
        reply(Err(to_platform_error(&Refusal::NotForAgents)));
    }

    fn record_denied(&self, agent: Audited<'_>, command: &str) {
        self.ports.audit.record(&Event::PermissionDenied {
            caller: agent,
            command,
            needs: None,
            reason: &Refusal::NotForAgents.to_string(),
        });
    }
}

/// Whether a call with `args` is about another window than `me`, or about state that apps share.
fn is_about_others(me: &InstanceId, args: &Value) -> bool {
    let is_other = |field, own| args.get(field).is_some_and(|it| !it.is_null() && it != own);
    is_other("instanceId", me.as_str()) || is_other("scope", "app")
}
