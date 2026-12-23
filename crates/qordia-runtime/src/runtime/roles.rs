//! What the desk has for its user: the apps and modules that list no roles, and those that list one
//! of the user's. For anyone else the desk is as if they were not listed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qordia_agents::{Catalogue, Grant};
use qordia_auth::Broker;
use qordia_core::{AppId, lock};
use qordia_fdc3::Directory;
use qordia_manifest::{App, Manifest, TeamDefaults};
use qordia_modules::{Loaded, Registry};
use qordia_permissions::Principal;
use qordia_theme::{ThemeError, ThemeStack, TokenTree, default_theme};
use serde_json::{Map, Value};

use super::Runtime;
use super::answers::Reply;

/// The team's defaults for users with a role, by its name.
pub type RoleDefaults = BTreeMap<String, TeamDefaults>;

/// The desk as a user with `roles` has it.
pub(super) struct Admitted {
    roles: BTreeSet<String>,
    /// The modules, and what they contribute together.
    pub(super) modules: Registry,
    /// What the desktop agent knows.
    pub(super) directory: Arc<Directory>,
    /// What each agent in the manifest may do, by its id, with the tools that those apps give: also
    /// one the user does not have, whose windows may yet close.
    pub(super) agents: BTreeMap<AppId, Grant>,
    /// The desk's theme with the tokens of the user's roles, if any has some.
    pub(super) theme: Option<ThemeStack>,
}

impl Admitted {
    /// Of the apps of `manifest` and the `modules`, those a user with `roles` has, on a desk that
    /// runs `headless` or not.
    pub(super) fn new(
        manifest: &Manifest,
        modules: &Registry,
        roles: BTreeSet<String>,
        headless: bool,
    ) -> Self {
        let modules = modules.only(|loaded| Principal::Module(loaded).is_for(&roles));
        let apps = manifest.apps().iter();
        let apps = apps.filter(|app| Principal::App(app).is_for(&roles));
        let catalogue = Arc::new(Catalogue::new(apps.clone()));
        let agents = manifest
            .apps()
            .iter()
            .filter_map(|app| Some((app.id.clone(), Grant::of(app, &catalogue)?)));
        let listed = modules.modules().iter().map(|loaded| &loaded.module);
        let directory = Directory::new(apps, listed);
        // A headless desk starts no app, so the agent offers only those that run.
        let directory = if headless {
            directory.launching_none()
        } else {
            directory
        };
        Self {
            directory: Arc::new(directory),
            agents: agents.collect(),
            roles,
            modules,
            theme: None,
        }
    }

    /// The same with the defaults in `team` for the user's roles, and their tokens over `theme`.
    fn with_team(mut self, team: &RoleDefaults, theme: Option<&ThemeStack>) -> Self {
        // The last one laid wins, so the first in the alphabet goes last.
        let theirs = team
            .iter()
            .rev()
            .filter(|(role, _)| self.roles.contains(*role));
        for (role, defaults) in theirs {
            // The desk said what does not apply as it started, but for a module the user has not.
            let _known = self.modules.add_team(defaults);
            if defaults.theme.is_empty() {
                continue;
            }
            // Each role's tokens resolve alone, though perhaps not over those of another.
            match with_tokens(self.theme.as_ref().or(theme), &defaults.theme) {
                Ok(laid) => self.theme = Some(laid),
                Err(error) => {
                    tracing::warn!(role, %error, "the team's theme for a role is left out");
                }
            }
        }
        self
    }

    pub(super) fn has(&self, app: &App) -> bool {
        Principal::App(app).is_for(&self.roles)
    }

    pub(super) fn has_module(&self, loaded: &Loaded) -> bool {
        Principal::Module(loaded).is_for(&self.roles)
    }

    /// Whether it has the same apps and modules as `other`.
    pub(super) fn is_same_desk(&self, other: &Self) -> bool {
        self.directory == other.directory && self.modules == other.modules
    }
}

impl Runtime {
    /// The team's defaults for users with a role are `team`.
    #[must_use]
    pub fn with_team(mut self, team: RoleDefaults) -> Self {
        self.team = team;
        self
    }

    /// What the desk has for its user now, until their windows have closed. With nobody signed in,
    /// what it has for everyone.
    pub(super) fn admitted(&self) -> Arc<Admitted> {
        Arc::clone(&lock(&self.admitted))
    }

    /// The same, but nothing once the user has signed out, as the next may have other roles: for
    /// the values of settings and the look.
    pub(super) fn admitted_now(&self) -> Option<Arc<Admitted>> {
        self.owner().map(|_| self.admitted())
    }

    /// The manifest's apps that the desk has for its user.
    pub(super) fn apps(&self) -> impl Iterator<Item = &App> {
        let admitted = self.admitted();
        let apps = self.manifest.apps().iter();
        apps.filter(move |app| admitted.has(app))
    }

    /// Has the desk be as a user with `roles` has it. Whether they are other roles than before.
    pub(super) fn set_roles(&self, roles: &BTreeSet<String>) -> bool {
        if *roles == self.admitted().roles {
            return false;
        }
        let admitted = Admitted::new(
            &self.manifest,
            &self.all_modules,
            roles.clone(),
            self.headless,
        )
        .with_team(&self.team, self.theme.as_ref());
        *lock(&self.admitted) = Arc::new(admitted);
        true
    }

    /// The signed-in user has other apps or modules than before: the windows and programs of the
    /// apps they lost close, and every module starts again, as its page may show what the desk had.
    pub(super) fn readmit(&self) {
        let admitted = self.admitted();
        let lost = self.instances_of(|app| !admitted.has(app));
        for instance in &lost {
            self.registry().close(instance);
        }
        self.close_windows(&lost);
        self.drop_clients(false);
        self.open_modules();
        self.refresh_keys();
        self.retext();
    }
}

/// Logs the roles of `broker`'s user, so IT can check how the desk grants them, or why they have
/// none when the provider's ID token did not list them.
pub(super) fn log_roles(broker: &Broker<Reply>) {
    let (Some(granting), Some(roles)) = (&broker.auth().roles, broker.roles()) else {
        return;
    };
    if let Some(missing) = broker.missing_roles() {
        tracing::warn!(claim = granting.claim, "{missing}");
    } else {
        tracing::info!(?roles, "the user's roles");
    }
}

/// The team's `tokens` over `theme`, or over the default theme when the desk has none, once they
/// resolve in every mode.
pub(crate) fn with_tokens(
    theme: Option<&ThemeStack>,
    tokens: &Map<String, Value>,
) -> Result<ThemeStack, ThemeError> {
    let team = TokenTree::parse(&Value::Object(tokens.clone()), "team.theme")?;
    let under = match theme {
        Some(stack) => stack.clone(),
        None => ThemeStack::plain(default_theme()?),
    };
    under.with_team(&team)
}
