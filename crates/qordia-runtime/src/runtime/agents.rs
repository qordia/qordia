//! The desk's agents: the apps whose manifest entry has an `agent` section. What one asks for is
//! judged here by the rules of `qordia-agents`, whichever way it asks: a platform call before it
//! runs, and an FDC3 request as the desktop agent answers it. What needs the user's approval waits
//! for it. Each use of a tool has an audit record, made as its answer leaves.

mod approving;
mod at_work;
mod cancelling;
mod carrying;
mod entering;
mod exchanges;
mod gateway;
mod phrases;
mod planning;
mod rules;
mod stopping;
mod tool_calls;
mod uses;
mod wording;

use core::time::Duration;
use std::mem;

use qordia_agents::{APPROVAL_WAIT, Asked, Grant, Permit, Refusal, Tool};
use qordia_audit::{AgentEvent, Caller as Audited, Event, Received, TraceId};
use qordia_core::{AppId, InstanceId, json_length, lock};
use qordia_manifest::App;
use qordia_permissions::{Command, Principal, check_bridge, check_command};
use qordia_types::audit_event_v1::ApprovalAnswer;
use serde_json::Value;

pub(super) use self::at_work::AtWork;
use self::at_work::Happened;
pub(super) use self::entering::Sent;
pub(super) use self::exchanges::Tokens;
pub(super) use self::phrases::CHANGED;
use self::planning::Plan;
use self::uses::Use;
use super::Runtime;
use super::answers::{Answer, Reply};
use super::caller::Caller;
use super::roles::Admitted;
use crate::error::{RuntimeError, to_platform_error};

/// One of the desk's agents that asks for something.
#[derive(Clone, Copy)]
pub(super) struct Asker<'a> {
    pub(super) me: &'a InstanceId,
    pub(super) app: &'a App,
    pub(super) grant: &'a Grant,
}

/// How long a request of `app` may wait for the user's approval, which only an agent's needs.
pub(super) fn approval_wait(app: &App) -> Duration {
    app.record
        .agent
        .as_ref()
        .map_or(Duration::ZERO, |_| APPROVAL_WAIT)
}

impl Runtime {
    /// Answers and records what the desk's agents did while the desktop agent was held, once it is
    /// free.
    pub(super) fn tell_of_agents(&self, happened: Vec<Happened>) {
        let audit = &self.ports.audit;
        for what in happened {
            match what {
                Happened::Joined(agent, instance, program) => {
                    let program = program.as_ref().and_then(approving::audited);
                    audit.record(&Event::Agent(AgentEvent::Connected {
                        agent: Audited::App(&agent, &instance),
                        program: program.as_ref(),
                    }));
                }
                Happened::Left(agent, instance) => {
                    let agent = Audited::App(&agent, &instance);
                    audit.record(&Event::Agent(AgentEvent::Stopped(agent)));
                }
                Happened::Denied(agent, instance, request) => {
                    self.record_denied(Audited::App(&agent, &instance), request);
                }
                Happened::Refused(used, refusal) => self.tell_refused(&used, &refusal),
                Happened::Answered(reply, answer) => reply(answer),
                Happened::Asks(held, wish, lasting) => self.ask_user(*held, wish, lasting),
                Happened::Unanswered(waiting) => {
                    self.conclude(*waiting, ApprovalAnswer::AgentLeft);
                }
                Happened::Cut(id, exchange) => {
                    let left = to_platform_error(&RuntimeError::AgentLeft);
                    self.cut(id, *exchange, Err(left));
                }
                Happened::Touched(instance, by) => self.mark_window(&instance, &by),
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

    /// Ends what agents still have under way as the desk ends, so that each has its record.
    pub(super) fn end_agents(&self) {
        self.end_approvals(ApprovalAnswer::SessionEnded, |_| true);
        self.end_exchanges(&RuntimeError::AgentLeft, |_| true);
        let mut work = lock(&self.agents);
        let (used, decided) = (mem::take(&mut work.waiting), mem::take(&mut work.decided));
        drop(work);
        let used = used.into_iter().map(|used| used.reply);
        for reply in used.chain(decided.into_iter().map(|decided| decided.reply)) {
            reply(Err(to_platform_error(&RuntimeError::AgentLeft)));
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

    /// Records that the FDC3 request of an agent with which it `used` a tool had a `refusal`. The answer
    /// to the agent has no room for the reason, so the log has it too, unless the agent makes so many
    /// calls that it would fill it.
    fn tell_refused(&self, used: &Use, refusal: &Refusal) {
        if *refusal != Refusal::TooManyCalls {
            let (agent, tool) = (&used.agent, &used.tool);
            tracing::warn!(%agent, tool, %refusal, "an agent was refused");
        }
        used.refused(&self.ports.audit, refusal);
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
        let by = caller.instance().and_then(|me| self.asker(me, &admitted));
        let Some(by) = by else {
            return Some(reply);
        };
        let reply = self.for_agents(by, command, args, reply)?;
        let is_tab = self.registry().arrangement().tabs(by.me).is_some();
        let tool = match by.grant.command(command, args, by.me, is_tab) {
            Asked::Own => return Some(reply),
            Asked::Never => {
                self.deny(by, command, reply);
                return None;
            }
            Asked::Tool(tool) => tool,
        };
        let (used, permit, reply) = self.admit(by, tool, json_length(args), None, reply)?;
        let Permit::Ask { lasting } = permit else {
            return Some(used.recorded(&self.ports, reply));
        };
        // Before the user is asked, as they cannot allow what the manifest does not.
        let over_bridge = matches!(caller, Caller::Bridge(_));
        let may = check_command(by.app.into(), command);
        let may = may.and_then(|()| {
            if over_bridge {
                check_bridge(command)
            } else {
                Ok(())
            }
        });
        match may {
            Ok(()) => {
                let plan = Plan::Own(command, args.clone());
                self.ask_for(by.grant, used, plan, lasting, reply);
            }
            Err(denied) => {
                let denied = to_platform_error(&denied);
                used.recorded(&self.ports, reply)(Err(denied));
            }
        }
        None
    }

    /// Answers the call of `command` by `by` if it is one that only agents make. Gives the reply back
    /// for any other.
    fn for_agents(
        &self,
        by: Asker<'_>,
        command: Command,
        args: &Value,
        reply: Reply,
    ) -> Option<Reply> {
        let passed = match command {
            Command::ListTools => Ok(Answer::Tools(by.grant.tools())),
            Command::ListEndpoints => Ok(Answer::Endpoints(by.grant.endpoints())),
            Command::CancelTool => self.cancel_tool(by, args).map(|()| Answer::Passed),
            Command::GatewayWrite => self.gateway_write(by, args).map(|()| Answer::Passed),
            Command::CallTool => {
                self.call_tool(by, args, reply);
                return None;
            }
            Command::GatewaySend => {
                self.gateway_send(by, args, reply);
                return None;
            }
            Command::GatewayRead => {
                self.gateway_read(by, args, reply);
                return None;
            }
            _ => return Some(reply),
        };
        reply(passed.map_err(|error| to_platform_error(&error)));
        None
    }

    /// The agent whose instance `me` is, if it is one's.
    fn asker<'a>(&'a self, me: &'a InstanceId, admitted: &'a Admitted) -> Option<Asker<'a>> {
        if admitted.agents.is_empty() {
            return None;
        }
        let Ok(Principal::App(app)) = self.whose(me) else {
            return None;
        };
        let grant = admitted.agents.get(&app.id)?;
        Some(Asker { me, app, grant })
    }

    /// The agent whose instance `me` used `tool`, and that tool, if it is still on its desk and may use
    /// it.
    fn still<'a>(
        &'a self,
        me: &'a InstanceId,
        tool: &str,
        admitted: &'a Admitted,
    ) -> Option<(Asker<'a>, &'a Tool)> {
        let by = self.asker(me, admitted)?;
        let tool = by.grant.usable(tool)?;
        admitted.has(by.app).then_some((by, tool))
    }

    /// The agent whose instance `me` is, by its id.
    pub(super) fn agent_of(&self, me: &InstanceId) -> Option<AppId> {
        let admitted = self.admitted();
        self.asker(me, &admitted).map(|by| by.app.id.clone())
    }

    /// Has `asker` use `tool`, if it may, or may once the user approves: gives back `reply`. Otherwise
    /// it answers. It gave `input_bytes`, and the call the id `trace` if it gave one.
    fn admit(
        &self,
        asker: Asker<'_>,
        tool: &Tool,
        input_bytes: usize,
        trace: Option<TraceId>,
        reply: Reply,
    ) -> Option<(Use, Permit, Reply)> {
        let mut used = Use {
            agent: asker.app.id.clone(),
            instance: asker.me.clone(),
            tool: tool.name.clone(),
            input_bytes,
            trace,
            since: self.ports.clock.now(),
            call: None,
            visit: None,
            approval: None,
        };
        let admitted = lock(&self.agents).admit(&mut used, asker.grant, tool);
        match admitted {
            Ok(permit) => Some((used, permit, reply)),
            Err(refusal) => {
                used.refused(&self.ports.audit, &refusal);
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
