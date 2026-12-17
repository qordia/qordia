//! The desk's modules once loaded: which run, what each may do, and what they contribute, merged
//! across all of them in the desk's order.

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{AppId, Limit};
use qordia_manifest::{Hotkey, ModuleEntry, ModuleSource, Permission};
use qordia_types::module_manifest_v1::{InterceptionPoint, NotificationAction, Slot};
use semver::Version;
use serde_json::Value;
use url::Url;

use crate::chain::Stop;
use crate::contributions::{Command, DockItem};
use crate::desk::Own;
use crate::id::ModuleId;
use crate::keys::{self, Clash};
use crate::locks::Locks;
use crate::module::Module;
use crate::resolve;
use crate::slots::shown_alone;

mod settings;
mod shortcuts;
mod team;

pub use settings::{Declared, Source};
pub use shortcuts::Shortcut;

/// A module the desk lists, with its manifest loaded.
#[derive(Clone, Debug)]
pub struct Listed {
    /// The desk's entry for it.
    pub entry: ModuleEntry,
    /// Its manifest.
    pub module: Module,
}

/// A module the desk runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    /// Its manifest.
    pub module: Module,
    /// The desk's entry for it.
    pub entry: ModuleEntry,
    /// What it may do: what it asks for, within the desk's ceiling.
    pub granted: BTreeSet<Permission>,
}

/// The permissions only the first module granted each uses.
const ROLES: [Permission; 3] = [
    Permission::IntentsResolve,
    Permission::NotificationsManage,
    Permission::AuthSignIn,
];

/// Something one module contributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contributed<T> {
    /// The module.
    pub module: ModuleId,
    /// What it contributes.
    pub item: T,
}

/// Why the desk does without a module, or without one of its contributions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The module.
    pub module: ModuleId,
    /// What is wrong.
    pub problem: String,
    /// How to fix it.
    pub fix: String,
    /// Where the desk lists the module, when it does without the module itself, not only without a
    /// contribution.
    pub left_out: Option<ModuleSource>,
}

impl Problem {
    /// A problem with one of `module`'s contributions, which the desk does without.
    pub(crate) fn new(
        module: &ModuleId,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self {
            module: module.clone(),
            problem: problem.into(),
            fix: fix.into(),
            left_out: None,
        }
    }

    /// A problem that leaves `module`, listed at `from`, out of the desk.
    pub(crate) fn leaving_out(
        module: &ModuleId,
        from: &ModuleSource,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self {
            left_out: Some(from.clone()),
            ..Self::new(module, problem, fix)
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            module,
            problem,
            fix,
            ..
        } = self;
        write!(f, "module `{module}`: {problem}\n  fix: {fix}")
    }
}

/// The desk's modules and what they contribute.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry {
    modules: Vec<Loaded>,
    commands: Vec<Contributed<Command>>,
    dock_items: Vec<Contributed<DockItem>>,
    /// The dock items' icons the runtime has read, as `data:` URLs, by item id.
    icons: BTreeMap<String, Url>,
    broadcast: Vec<Stop>,
    locks: Locks,
    /// The team's values for settings, each one the setting allows, by id.
    team: BTreeMap<String, Value>,
    /// The team's keys for commands, by command id, the last added first.
    team_keys: Vec<BTreeMap<String, Hotkey>>,
    /// The runtime's own settings, by name.
    own: Own,
}

impl Registry {
    /// The registry of `listed`, in the desk's order, for runtime version `runtime` and a desk
    /// whose apps are `apps`, with every problem found. A module is refused when its `engine`
    /// leaves out the runtime, or when its id, or its key, is taken by an earlier module or an
    /// app. A contribution that clashes with an earlier one is dropped, and so is a dock item
    /// whose command no module contributes, or an interceptor past a full chain.
    #[must_use]
    pub fn build(listed: Vec<Listed>, apps: &[AppId], runtime: &Version) -> (Self, Vec<Problem>) {
        debug_assert!(listed.len() <= Limit::Modules.max());
        let mut problems = Vec::new();
        let modules = resolve::accept(listed, apps, runtime, &mut problems);
        keys::unknown_commands(&modules, &mut problems);
        let mut registry = Self {
            modules,
            ..Self::default()
        };
        registry.merge(&mut problems);
        for role in ROLES {
            resolve::one_holder(&registry.modules, role, &mut problems);
        }
        (registry, problems)
    }

    /// The registry of the modules that `picks` accepts, as if the desk listed no others: what one
    /// of them contributes no longer clashes with what the rest do.
    #[must_use]
    pub fn only(&self, picks: impl Fn(&Loaded) -> bool) -> Self {
        let mut some = self.clone();
        some.modules.retain(picks);
        // The desk heard of every problem as it started.
        some.merge(&mut Vec::new());
        some
    }

    /// Works out what the modules contribute together.
    fn merge(&mut self, problems: &mut Vec<Problem>) {
        let clash = &mut |clash: Clash<'_>| problems.push(keys::desk_clash(&clash));
        self.commands = keys::commands(&self.modules, &self.team_keys, clash);
        self.dock_items = resolve::dock_items(&self.modules, &self.commands, problems);
        let point = InterceptionPoint::Fdc3Broadcast;
        self.broadcast = resolve::interceptors(&self.modules, point, problems);
    }

    /// The modules the desk runs, in its order.
    #[must_use]
    pub fn modules(&self) -> &[Loaded] {
        &self.modules
    }

    /// The module with this id.
    #[must_use]
    pub fn module(&self, id: &ModuleId) -> Option<&Loaded> {
        self.modules.iter().find(|m| m.module.id == *id)
    }

    /// Every module's commands, in the desk's order, each with the key that runs it.
    #[must_use]
    pub fn commands(&self) -> &[Contributed<Command>] {
        &self.commands
    }

    /// The commands that the desk's tray menu lists, in the desk's order.
    pub fn tray_commands(&self) -> impl Iterator<Item = &Contributed<Command>> {
        self.commands.iter().filter(|command| command.item.tray)
    }

    /// The command with this id.
    #[must_use]
    pub fn command(&self, id: &str) -> Option<&Contributed<Command>> {
        self.commands.iter().find(|c| c.item.id == id)
    }

    /// The dock items whose command a module contributes, by `order`, then in the desk's order.
    #[must_use]
    pub fn dock_items(&self) -> &[Contributed<DockItem>] {
        &self.dock_items
    }

    /// The icon of the dock item `id`, once the runtime has read it into a `data:` URL.
    #[must_use]
    pub fn icon(&self, id: &str) -> Option<&Url> {
        self.icons.get(id)
    }

    /// Keeps the dock items' icons the runtime has read, as `data:` URLs, by item id. Only the
    /// icons of the registry's dock items are kept.
    pub fn set_icons(&mut self, mut icons: BTreeMap<String, Url>) {
        icons.retain(|id, _| self.dock_items.iter().any(|d| d.item.id == *id));
        self.icons = icons;
    }

    /// Keeps the settings machine policy locks.
    pub fn set_locks(&mut self, locks: Locks) {
        self.locks = locks;
    }

    /// Whether machine policy locks the setting `id`, such as `qordia.dock.position`, so the user
    /// may not change it.
    #[must_use]
    pub fn is_locked(&self, id: &str) -> bool {
        self.locks.locks(id)
    }

    /// The notification actions for a context of type `context_type`, in the desk's order.
    pub fn notification_actions<'a>(
        &'a self,
        context_type: &'a str,
    ) -> impl Iterator<Item = (&'a ModuleId, &'a NotificationAction)> + 'a {
        self.modules.iter().flat_map(move |loaded| {
            let actions = loaded.module.contributes.notification_actions.iter();
            let matching = actions.filter(move |a| a.contexts.iter().any(|c| c == context_type));
            matching.map(move |action| (&loaded.module.id, action))
        })
    }

    /// The interceptors at `point`, in the order they run, at most
    /// [`Limit::InterceptorsPerChain`].
    #[must_use]
    pub fn interceptors(&self, point: InterceptionPoint) -> &[Stop] {
        match point {
            InterceptionPoint::Fdc3Broadcast => &self.broadcast,
        }
    }

    /// The module that asks the user which app should handle an intent: the first granted
    /// `intents.resolve`.
    #[must_use]
    pub fn resolver(&self) -> Option<&ModuleId> {
        self.holder(Permission::IntentsResolve)
    }

    /// The module that receives every notification: the first granted `notifications.manage`.
    #[must_use]
    pub fn notification_center(&self) -> Option<&ModuleId> {
        self.holder(Permission::NotificationsManage)
    }

    /// The module that alone uses `permission`, when it is a role, such as `intents.resolve`,
    /// and a module has it.
    #[must_use]
    pub fn holder(&self, permission: Permission) -> Option<&ModuleId> {
        let holder = ROLES
            .contains(&permission)
            .then(|| self.first_granted(permission));
        holder.flatten().map(|m| &m.module.id)
    }

    /// The module that shows `slot`: the first in the desk's order that fills it. The holder of
    /// `auth.signIn`, which only a module that fills `sign-in` may ask for, shows `sign-in`, so a
    /// desk that does not grant it shows the runtime's own page.
    #[must_use]
    pub fn slot(&self, slot: Slot) -> Option<&Loaded> {
        match slot {
            Slot::SignIn => self.first_granted(Permission::AuthSignIn),
            Slot::Splash | Slot::EmptyWorkspace => {
                let mut modules = self.modules.iter();
                modules.find(|m| m.module.contributes.slots.contains(&slot))
            }
        }
    }

    /// The web modules that run while someone is signed in, in the desk's order: all but those
    /// that show a slot on their own, which run only in the windows the desk opens for it.
    pub fn session_modules(&self) -> impl Iterator<Item = &Loaded> {
        let runs = |m: &&Loaded| {
            let slots = &m.module.contributes.slots;
            m.module.script().is_some() && !slots.iter().any(|s| shown_alone(*s))
        };
        self.modules.iter().filter(runs)
    }

    fn first_granted(&self, permission: Permission) -> Option<&Loaded> {
        self.modules
            .iter()
            .find(|m| m.granted.contains(&permission))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_icons_of_its_dock_items_are_kept() {
        let item = DockItem {
            id: "acme.audit.dock".to_owned(),
            title: "Audit".to_owned(),
            icon: None,
            command: "acme.audit.show".to_owned(),
            order: 0,
        };
        let module = ModuleId::parse("acme.audit").unwrap();
        let dock_items = vec![Contributed { module, item }];
        let mut registry = Registry {
            dock_items,
            ..Registry::default()
        };
        let data = Url::parse("data:image/svg+xml;base64,PHN2Zy8+").unwrap();
        let read = ["acme.audit.dock", "acme.audit.lost"].map(|id| (id.to_owned(), data.clone()));
        registry.set_icons(read.into());
        assert_eq!(registry.icon("acme.audit.dock"), Some(&data));
        assert_eq!(registry.icon("acme.audit.lost"), None);
    }
}
