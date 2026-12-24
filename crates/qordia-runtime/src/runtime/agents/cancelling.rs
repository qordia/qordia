//! `cancel_tool`: an agent gives up on a call that waits for the user, so that a late yes does nothing.

use qordia_agents::Refusal;
use qordia_core::{InstanceId, lock};
use qordia_types::audit_event_v1::ApprovalAnswer;
use serde::Deserialize;
use serde_json::Value;

use super::approving::Held;
use crate::error::{RuntimeError, to_platform_error};
use crate::runtime::Runtime;
use crate::runtime::calls::read;

/// The arguments of `cancel_tool`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cancel {
    call_id: String,
}

impl Runtime {
    /// `cancel_tool`: the agent's instance `me` gives up on its call with the id in `args`, as far as
    /// that waits for the user. If a program at the door waits for nothing else, they are
    /// no longer asked about it.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::BadCall`] without an id, or [`Limit::SentAtDoor`] when the program sent as much
    /// as it may while it is let in.
    pub(super) fn cancel_tool(&self, me: &InstanceId, args: &Value) -> Result<(), RuntimeError> {
        let Cancel { call_id } = read(args)?;
        let (mut withdrawn, mut idle) = (Vec::new(), false);
        if let Some(door) = lock(&self.agents).doors.get_mut(me) {
            withdrawn = door.withdraw(&call_id)?;
            idle = door.is_idle();
        }
        for reply in withdrawn {
            reply(Err(to_platform_error(&Refusal::Withdrawn)));
        }
        if idle {
            self.end_approvals(
                ApprovalAnswer::Withdrawn,
                |waiting| matches!(&waiting.held, Held::Entry(program) if program == me),
            );
        }
        self.end_call(me, &call_id);
        Ok(())
    }

    /// The user is no longer asked about the call `call_id` of the agent's instance `me`.
    pub(super) fn end_call(&self, me: &InstanceId, call_id: &str) {
        self.end_approvals(
            ApprovalAnswer::Withdrawn,
            |waiting| matches!(&waiting.held, Held::Use(used, _) if used.instance == *me && used.call.as_deref() == Some(call_id)),
        );
    }
}
