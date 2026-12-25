//! What the tray says of the desk's agents, and stopping one from there.

use std::mem;

use qordia_agents::Refusal;
use qordia_audit::{AgentEvent, Event};
use qordia_core::{AppId, lock};
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::{AgentAction, AgentText, AgentsText};

use super::at_work::Did;
use super::phrases as says;
use crate::runtime::Runtime;
use crate::runtime::texts::Texts;

impl Runtime {
    /// The user stops `agent`, from the tray: its windows close, its programs are disconnected, what
    /// it waits for is refused and what they allowed it ends. It is off the desk until the desk ends,
    /// whoever signs in. Only the host's tray may call this.
    pub fn stop_agent(&self, agent: &AppId) {
        if !self.set_stopped(agent) {
            return;
        }
        let interrupted = Event::Agent(AgentEvent::Interrupted(agent));
        self.ports.audit.record(&interrupted);
        lock(&self.agents).approvals.forget(Some(agent));
        self.end_approvals(ApprovalAnswer::AgentStopped, |waiting| {
            waiting.wish.agent == *agent
        });
        self.end_exchanges(&Refusal::Stopped.into(), |call| call.agent == *agent);
        self.close_lost();
        self.retext();
    }

    /// Follows the answers that nothing has followed yet, ends what agents leave unread, and has the tray
    /// say what they did lately, if that has changed.
    pub(in crate::runtime) fn agents_tick(&self) {
        self.follow_answers();
        self.end_unread();
        let changed = mem::take(&mut lock(&self.agents).changed);
        if changed {
            self.retext();
        }
    }

    /// What the tray says in `texts` of the agents that are on the desk, and of those the user
    /// stopped. `None` when there are none.
    pub(in crate::runtime) fn agents_text(&self, texts: &Texts<'_>) -> Option<AgentsText> {
        let admitted = self.admitted();
        let work = lock(&self.agents);
        let text = |id: &AppId| {
            let stopped = admitted.is_stopped(id);
            if !stopped && !work.has(id) {
                return None;
            }
            let title = self.any_app(id).ok()?.title.as_str();
            let named = [("agent", title)];
            let did = work.latest.get(id).into_iter().flatten();
            Some(AgentText {
                title: if stopped {
                    texts.phrase(says::STOPPED, &named)
                } else {
                    title.to_owned()
                },
                did: did.map(|did| action(did, texts)).collect(),
                stop: (!stopped).then(|| texts.phrase(says::STOP, &named)),
                app: id.clone(),
            })
        };
        let agents: Vec<AgentText> = admitted.agents.keys().filter_map(text).collect();
        drop(work);
        (!agents.is_empty()).then(|| AgentsText {
            title: texts.phrase(says::AGENTS, &[]),
            agents,
        })
    }
}

fn action(did: &Did, texts: &Texts<'_>) -> AgentAction {
    let phrase = if did.allowed {
        says::ALLOWED
    } else {
        says::REFUSED
    };
    AgentAction {
        at: did.at,
        text: texts.phrase(phrase, &[("tool", &did.tool)]),
    }
}
