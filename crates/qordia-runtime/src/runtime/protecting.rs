//! What the user may take out of the windows of apps and modules.

use qordia_audit::{Caller, Event};
use qordia_core::InstanceId;
use qordia_permissions::{Principal, protection};
use qordia_types::manifest_v1::Allowance;
use qordia_windows::Protection;

use super::Runtime;

/// The window `instance` of `who`, as audit records name it.
pub(super) fn audited_as<'a>(who: Principal<'a>, instance: &'a InstanceId) -> Caller<'a> {
    match who {
        Principal::App(app) => Caller::App(&app.id, instance),
        Principal::Module(loaded) => Caller::Module(loaded.module.id.as_str()),
    }
}

impl Runtime {
    /// What the user may take out of the windows of `who`.
    pub(super) fn protection_of(&self, who: Principal<'_>) -> Protection {
        protection(who, self.manifest.protection())
    }

    /// Records that the window of `instance`, which has opened, should stay out of captures, if the
    /// system cannot keep it out.
    pub(super) fn check_capture(&self, instance: &InstanceId) {
        let Ok(who) = self.owner_of(instance) else {
            return;
        };
        if self.protection_of(who).capture == Allowance::Allow || self.ports.host.blocks_capture() {
            return;
        }
        let whose = audited_as(who, instance);
        tracing::warn!(
            id = whose.id(),
            "this system cannot keep the window out of screenshots"
        );
        self.ports.audit.record(&Event::WindowUnprotected(whose));
    }
}
