//! Calls refused: for a permission only one module uses, and the audit record of each refusal.

use qordia_audit::Event;
use qordia_auth::AuthError;
use qordia_core::InstanceId;
use qordia_permissions::{Command, Denied, Principal, listed_permission};

use super::Runtime;
use super::protecting::audited_as;
use crate::error::RuntimeError;

impl Runtime {
    /// Whether `who` may use the permission `command` needs, when only one module uses it: the
    /// first module granted it.
    pub(super) fn check_role(
        &self,
        who: Principal<'_>,
        command: Command,
    ) -> Result<(), RuntimeError> {
        let (Principal::Module(loaded), Some(permission)) = (who, listed_permission(command))
        else {
            return Ok(());
        };
        match self.admitted().modules.holder(permission) {
            Some(holder) if *holder != loaded.module.id => Err(RuntimeError::NotTheHolder {
                holder: holder.clone(),
                permission,
            }),
            _ => Ok(()),
        }
    }

    /// Has the auditor record that the call of `command` by `caller` was refused, if `error` is
    /// the desk refusing what the caller may not do, with the permission that would have let it.
    /// The runtime's own sign-in page calls only what it is for, so it is not recorded.
    pub(super) fn audit_refusal(
        &self,
        caller: Option<&InstanceId>,
        command: Command,
        error: &RuntimeError,
    ) {
        let needs = match error {
            RuntimeError::Denied(
                Denied::Permission { needs, .. }
                | Denied::NotAsked { needs, .. }
                | Denied::Ceiling { needs, .. },
            )
            | RuntimeError::NotTheHolder {
                permission: needs, ..
            } => Some(needs.to_string()),
            RuntimeError::Denied(_)
            | RuntimeError::NotAnApp(_)
            | RuntimeError::NotOwnCommand { .. }
            | RuntimeError::NotDev
            | RuntimeError::Locked(_)
            | RuntimeError::Auth(AuthError::Undeclared { .. }) => None,
            _ => return,
        };
        let Some(instance) = caller else {
            return;
        };
        let Ok(who) = self.whose(instance) else {
            return;
        };
        self.ports.audit.record(&Event::PermissionDenied {
            caller: audited_as(who, instance),
            command: command.name(),
            needs: needs.as_deref(),
            reason: &error.to_string(),
        });
    }
}
