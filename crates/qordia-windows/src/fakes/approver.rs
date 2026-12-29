//! A fake of the `Approver` port.

use std::sync::{Arc, Barrier, Mutex};

use qordia_core::{ApprovalId, lock};

use crate::approving::{ApprovalText, Approver};

/// The `Approver` port in memory: what it shows, until the runtime closes it.
#[derive(Debug, Default)]
pub struct FakeApprover {
    shown: Mutex<Vec<(ApprovalId, ApprovalText)>>,
    gate: Mutex<Option<Arc<Barrier>>>,
}

impl FakeApprover {
    /// The approvals that show, oldest first.
    #[must_use]
    pub fn shown(&self) -> Vec<(ApprovalId, ApprovalText)> {
        lock(&self.shown).clone()
    }

    /// Those that show, oldest first, which it forgets.
    #[must_use]
    pub fn take(&self) -> Vec<(ApprovalId, ApprovalText)> {
        core::mem::take(&mut lock(&self.shown))
    }

    /// Holds up the next approval that closes, between two waits of another thread at the gate.
    #[must_use]
    pub fn hold_up(&self) -> Arc<Barrier> {
        let gate = Arc::new(Barrier::new(2));
        *lock(&self.gate) = Some(Arc::clone(&gate));
        gate
    }
}

impl Approver for FakeApprover {
    fn show(&self, id: &ApprovalId, text: &ApprovalText) {
        lock(&self.shown).push((id.clone(), text.clone()));
    }

    fn close(&self, id: &ApprovalId) {
        lock(&self.shown).retain(|(shown, _)| shown != id);
        let gate = lock(&self.gate).take();
        if let Some(gate) = gate {
            gate.wait();
            gate.wait();
        }
    }
}
