//! Turns manifest permissions into decisions: which IPC commands an app or a module may call,
//! whose windows it may see and control, whose state it may use, what the user may take out of its
//! windows, and which files of a static bundle a request may read.
//!
//! Domain crate: pure Rust with no Tauri, no I/O and no async runtime. The runtime applies these
//! decisions to every call, and the Tauri adapter translates them into capabilities and file
//! reads.
#![forbid(unsafe_code)]

mod bundle;
mod command;

use std::collections::BTreeSet;

use qordia_core::{AppId, AppKey, Classify, ErrorCode};
use qordia_manifest::{App, AppSource, Permission, for_modules_only};
use qordia_modules::{Loaded, ModuleId};
use qordia_types::state_event_v1::StateScope;
use qordia_windows::Protection;

pub use bundle::{PathRejection, bundle_file};
pub use command::Command;
use command::Grant;

/// Who calls: one of the desk's apps, or one of its modules.
#[derive(Clone, Copy, Debug)]
pub enum Principal<'a> {
    /// An app, with the permissions its entry in the desk's manifest lists.
    App(&'a App),
    /// A module, with the permissions it asks for within the desk's ceiling.
    Module(&'a Loaded),
}

impl<'a> Principal<'a> {
    /// Whether the desk has it for a user with `roles`: one it lists, unless it lists none.
    #[must_use]
    pub fn is_for(self, roles: &BTreeSet<String>) -> bool {
        let listed = match self {
            Self::App(app) => &app.roles,
            Self::Module(loaded) => &loaded.entry.roles,
        };
        listed.is_empty() || !listed.is_disjoint(roles)
    }

    /// Its id, as FDC3 and the window registries know it.
    #[must_use]
    pub const fn app_id(self) -> &'a AppId {
        match self {
            Self::App(app) => &app.id,
            Self::Module(loaded) => loaded.module.id.app_id(),
        }
    }
}

impl<'a> From<&'a App> for Principal<'a> {
    fn from(app: &'a App) -> Self {
        Self::App(app)
    }
}

/// Why an app or a module may not do what it asked. Each names the file to change.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Denied {
    /// An app's entry in the desk's manifest lacks a permission.
    #[error("app `{app}` needs the `{needs}` permission in the desk's manifest")]
    Permission {
        /// The app.
        app: AppId,
        /// The permission that would allow it.
        needs: Permission,
    },
    /// A module's manifest does not ask for a permission.
    #[error("module `{module}` needs the `{needs}` permission in its qordia-module.json")]
    NotAsked {
        /// The module.
        module: ModuleId,
        /// The permission that would allow it.
        needs: Permission,
    },
    /// A module asks for a permission that the desk's entry for it leaves out.
    #[error(
        "module `{module}` needs the `{needs}` permission in its entry's `permissions` in the desk's manifest"
    )]
    Ceiling {
        /// The module.
        module: ModuleId,
        /// The permission that would allow it.
        needs: Permission,
    },
    /// Only apps may call the command.
    #[error("`{}` is for apps, not modules", .0.name())]
    AppsOnly(Command),
    /// Only modules may call the command.
    #[error("`{}` is for modules, not apps", .0.name())]
    ModulesOnly(Command),
    /// Only apps share state.
    #[error("module `{0}` keeps state of its own only: the scope `app`")]
    OwnStateOnly(ModuleId),
    /// Only an agent has tools.
    #[error("`{}` is for agents: apps with an `agent` section in the desk's manifest", .0.name())]
    AgentsOnly(Command),
    /// The runtime's sign-in page only signs the user in or out.
    #[error("the sign-in page cannot call `{}`", .0.name())]
    NotForSignIn(Command),
    /// A program on the local bridge has no window, so it calls only what [`check_bridge`] allows.
    #[error("`{}` cannot be called over the local bridge", .0.name())]
    NotOverBridge(Command),
}

impl Classify for Denied {
    fn code(&self) -> ErrorCode {
        ErrorCode::PermissionDenied
    }
}

/// The permission a manifest must list to call `command`, if one does.
#[must_use]
pub const fn listed_permission(command: Command) -> Option<Permission> {
    match command.grant() {
        Grant::Listed(permission) => Some(permission),
        _ => None,
    }
}

/// Whether `who` may call `command` at all. [`check_window`] decides for which windows, and
/// [`check_state`] for which state.
///
/// # Errors
///
/// [`Denied`] when it may not.
pub fn check_command(who: Principal<'_>, command: Command) -> Result<(), Denied> {
    match (command.grant(), who) {
        (Grant::Everyone, _)
        | (Grant::Apps, Principal::App(_))
        | (Grant::Modules, Principal::Module(_)) => Ok(()),
        (Grant::Agents, Principal::App(app)) if app.record.agent.is_some() => Ok(()),
        (Grant::Agents, _) => Err(Denied::AgentsOnly(command)),
        (Grant::Apps, Principal::Module(_)) => Err(Denied::AppsOnly(command)),
        (Grant::Modules, Principal::App(_)) => Err(Denied::ModulesOnly(command)),
        (Grant::Listed(permission), Principal::App(_)) if for_modules_only(permission) => {
            Err(Denied::ModulesOnly(command))
        }
        (Grant::Listed(permission), who) => listed(who, permission),
    }
}

/// Whether `who` may see, control and hear from the windows of the app `owner`: an app its own
/// always, and any app's with `windows.manage`.
///
/// # Errors
///
/// [`Denied`] when it may not.
pub fn check_window(who: Principal<'_>, owner: &AppId) -> Result<(), Denied> {
    match who {
        Principal::App(app) if app.id == *owner => Ok(()),
        who => listed(who, Permission::WindowsManage),
    }
}

/// Whether `who` may use the state in `scope`: its own always, and what apps share if it is an app
/// with `state.shared`.
///
/// # Errors
///
/// [`Denied`] when it may not.
pub fn check_state(who: Principal<'_>, scope: StateScope) -> Result<(), Denied> {
    match (scope, who) {
        (StateScope::App, _) => Ok(()),
        (_, Principal::App(_)) => listed(who, Permission::StateShared),
        (_, Principal::Module(loaded)) => Err(Denied::OwnStateOnly(loaded.module.id.clone())),
    }
}

/// What the user may take out of the windows of `who`, on a desk whose windows all let them take no
/// more than `desk`.
#[must_use]
pub fn protection(who: Principal<'_>, desk: Protection) -> Protection {
    match who {
        Principal::App(app) => desk.and(app.protection),
        Principal::Module(_) => desk,
    }
}

fn listed(who: Principal<'_>, needs: Permission) -> Result<(), Denied> {
    match who {
        Principal::App(app) if app.permissions.contains(&needs) => Ok(()),
        Principal::Module(loaded) if loaded.granted.contains(&needs) => Ok(()),
        Principal::App(app) => Err(Denied::Permission {
            app: app.id.clone(),
            needs,
        }),
        Principal::Module(loaded) => {
            let module = loaded.module.id.clone();
            if loaded.module.permissions.contains(&needs) {
                Err(Denied::Ceiling { module, needs })
            } else {
                Err(Denied::NotAsked { module, needs })
            }
        }
    }
}

/// Whether the runtime's own sign-in page may call `command`: reading the session and its own
/// strings, signing in, and signing out.
///
/// # Errors
///
/// [`Denied::NotForSignIn`] when it may not.
pub const fn check_sign_in(command: Command) -> Result<(), Denied> {
    match command {
        Command::GetSession
        | Command::GetStrings
        | Command::SignIn
        | Command::CancelSignIn
        | Command::SignOut => Ok(()),
        _ => Err(Denied::NotForSignIn(command)),
    }
}

/// Whether a program on the local bridge may call `command`, before its permissions are checked:
/// state, events, access tokens and the user, intent choices, and an agent's tools. It has no
/// window, so nothing about windows, the screen or the desk's look.
///
/// # Errors
///
/// [`Denied::NotOverBridge`] when it may not.
pub const fn check_bridge(command: Command) -> Result<(), Denied> {
    match command {
        Command::GetState
        | Command::SetState
        | Command::DeleteState
        | Command::WatchEvents
        | Command::GetToken
        | Command::GetUser
        | Command::ListTools
        | Command::CallTool
        | Command::CancelTool
        | Command::ListEndpoints
        | Command::GatewayWrite
        | Command::GatewaySend
        | Command::GatewayRead
        | Command::Fdc3ChooseIntent => Ok(()),
        _ => Err(Denied::NotOverBridge(command)),
    }
}

/// The commands [`check_sign_in`] allows.
#[must_use]
pub fn sign_in_commands() -> BTreeSet<Command> {
    let commands = Command::ALL.iter().copied();
    commands
        .filter(|&command| check_sign_in(command).is_ok())
        .collect()
}

/// Where an app's commands may be called from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The app's own bundle origin, which the runtime serves.
    Local,
    /// Pages on this network origin only: scheme, host and port, such as
    /// `https://charts.acme.example`.
    Remote(url::Origin),
}

/// What one app may do over IPC: these commands, from its windows, on its origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Access {
    /// The app's key, which names its windows.
    pub key: AppKey,
    /// Where the commands may be called from.
    pub origin: Origin,
    /// The commands granted.
    pub commands: BTreeSet<Command>,
}

/// The access an app or a module gets, from its own origin only: the commands
/// [`check_command`] allows it. A module also gets those a permission could grant it, so that
/// calling one without the permission reaches the runtime, whose refusal names the file to
/// change. A module's page is the runtime's, so local, even for a module from a URL. `None` for an
/// app with no windows to call from.
#[must_use]
pub fn decide(who: Principal<'_>) -> Option<Access> {
    let (key, origin) = match who {
        Principal::App(app) => match &app.source {
            AppSource::Bundle { .. } => (&app.key, Origin::Local),
            AppSource::Remote(url) => (&app.key, Origin::Remote(url.origin())),
            AppSource::Bridge | AppSource::Native(_) => return None,
        },
        Principal::Module(loaded) if loaded.module.script().is_some() => {
            (loaded.module.id.key(), Origin::Local)
        }
        // An extension's program has no page to call from.
        Principal::Module(_) => return None,
    };
    let commands = Command::ALL.iter().copied();
    let commands = commands.filter(|command| match (who, command.grant()) {
        (Principal::Module(_), Grant::Listed(_)) => true,
        _ => check_command(who, *command).is_ok(),
    });
    Some(Access {
        key: key.clone(),
        origin,
        commands: commands.collect(),
    })
}

#[cfg(test)]
mod tests;
