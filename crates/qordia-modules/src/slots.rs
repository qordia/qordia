//! Slots: screens of the desk that a module shows in place of the runtime's own.

use qordia_manifest::{Issue, Issues, Permission};
use qordia_types::module_manifest_v1::Slot;

use crate::contributions::Contributions;

/// Whether a module shows `slot` on its own, in a window the desk opens while the slot is due,
/// when nobody may be signed in: `sign-in` and `splash`.
#[must_use]
pub const fn shown_alone(slot: Slot) -> bool {
    matches!(slot, Slot::SignIn | Slot::Splash)
}

/// The permissions a module that shows a slot on its own may ask for: its page runs only then,
/// when nobody may be signed in.
const ALONE: [Permission; 2] = [Permission::AuthSignIn, Permission::AuthSignOut];

/// Checks the slots a module fills against the `permissions` it asks for and what else it
/// `contributes`: `sign-in` needs `auth.signIn`, `auth.signIn` is only for `sign-in`, and a module
/// that shows a slot on its own contributes nothing but such slots, and asks for no permission
/// but [`ALONE`], as its page runs only then.
pub(crate) fn check(permissions: &[Permission], contributes: &Contributions, issues: &mut Issues) {
    let slots = &contributes.slots;
    let more = more_than_slots(contributes) || slots.iter().any(|slot| !shown_alone(*slot));
    if let Some(&alone) = slots.iter().find(|slot| shown_alone(**slot)) {
        for (i, permission) in permissions.iter().enumerate() {
            if !ALONE.contains(permission) {
                let problem = format!(
                    "a module that fills `{alone}` runs only while it shows, when nobody may be signed in, so it cannot use `{permission}`"
                );
                let fix = "ask only for `auth.signIn` and `auth.signOut`, and move the rest to a module of its own";
                issues.push(Issue::new(format!("permissions[{i}]"), problem, fix));
            }
        }
    }
    let signs_in = permissions
        .iter()
        .position(|p| *p == Permission::AuthSignIn);
    for (i, &slot) in slots.iter().enumerate() {
        let at = format!("contributes.slots[{i}]");
        if slot == Slot::SignIn && signs_in.is_none() {
            let problem = "the `sign-in` slot needs the `auth.signIn` permission";
            issues.push(Issue::new(
                at.clone(),
                problem,
                "add `auth.signIn` to `permissions`",
            ));
        }
        if shown_alone(slot) && more {
            let problem = format!(
                "a module that fills `{slot}` runs only while it shows, so it contributes nothing else"
            );
            let fix = "move what else the module contributes to a module of its own";
            issues.push(Issue::new(at, problem, fix));
        }
    }
    if let Some(i) = signs_in
        && !slots.contains(&Slot::SignIn)
    {
        let problem = "`auth.signIn` is for the module that fills the `sign-in` slot";
        let fix = "add `sign-in` to `contributes.slots`, or remove `auth.signIn`";
        issues.push(Issue::new(format!("permissions[{i}]"), problem, fix));
    }
}

/// Whether `contributes` holds anything but slots. Naming every field keeps a new kind of
/// contribution from slipping past.
fn more_than_slots(contributes: &Contributions) -> bool {
    let Contributions {
        commands,
        dock_items,
        settings,
        intents,
        notification_actions,
        interceptors,
        slots: _,
    } = contributes;
    let none = commands.is_empty()
        && dock_items.is_empty()
        && settings.is_empty()
        && intents.is_empty()
        && notification_actions.is_empty()
        && interceptors.is_empty();
    !none
}
