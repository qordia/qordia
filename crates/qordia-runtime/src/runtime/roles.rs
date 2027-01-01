//! What the desk has for its user: the apps and modules that list no roles, and those that list one
//! of the user's. For anyone else the desk is as if they were not listed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qordia_agents::{Approving, Catalogue, Grant};
use qordia_auth::Broker;
use qordia_core::{AppId, lock};
use qordia_fdc3::Directory;
use qordia_manifest::{App, Manifest, TeamDefaults};
use qordia_modules::{Loaded, Registry};
use qordia_permissions::Principal;
#[cfg(not(target_arch = "wasm32"))]
use qordia_policy::{AgentApprovals, Policies};
use qordia_theme::{ThemeError, ThemeStack, TokenTree, default_theme};
use serde_json::{Map, Value};

use super::answers::Reply;
use super::{Ports, Runtime};

/// The team's defaults for users with a role, by its name.
pub type RoleDefaults = BTreeMap<String, TeamDefaults>;

/// The roles of a user, and the agents that they stopped.
pub(super) type Has = (BTreeSet<String>, BTreeSet<AppId>);

/// What the desk can do, whoever its user is.
#[derive(Clone, Copy)]
pub(super) struct DeskKind {
    /// Whether it runs headless, without windows.
    pub(super) headless: bool,
    /// Whether programs may join it.
    bridged: bool,
    /// When its user approves what agents do.
    pub(super) approving: Approving,
}

impl DeskKind {
    /// That of a desk with `ports`, which has windows.
    pub(super) fn of(ports: &Ports) -> Self {
        Self {
            headless: false,
            bridged: ports.bridge.is_some(),
            approving: Approving::by(ports.approver.is_some()),
        }
    }

    /// Whether the desktop agent may start `app`. A headless desk starts none, and a program that cannot
    /// join would never get what it was started for.
    fn starts(self, app: &App) -> bool {
        !self.headless && (self.bridged || !app.source.may_join())
    }
}

/// The desk as a user with `roles` has it.
pub(super) struct Admitted {
    roles: BTreeSet<String>,
    /// The agents that its user stopped, which are off the desk.
    stopped: BTreeSet<AppId>,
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
    /// Of the apps of `manifest` and the `modules`, those a user with `roles` has who `stopped` those
    /// agents, on a desk of this `kind`.
    pub(super) fn new(
        manifest: &Manifest,
        modules: &Registry,
        (roles, stopped): Has,
        kind: DeskKind,
    ) -> Self {
        let modules = modules.only(|loaded| Principal::Module(loaded).is_for(&roles));
        let apps = manifest.apps().iter();
        let apps =
            apps.filter(|app| Principal::App(app).is_for(&roles) && !stopped.contains(&app.id));
        let catalogue = Arc::new(Catalogue::new(apps.clone(), manifest.endpoints()));
        let agents = manifest.apps().iter().filter_map(|app| {
            let grant = Grant::of(app, &catalogue, kind.approving)?;
            let grant = if stopped.contains(&app.id) {
                grant.stopped()
            } else {
                grant
            };
            Some((app.id.clone(), grant))
        });
        let listed = modules.modules().iter().map(|loaded| &loaded.module);
        let directory = Directory::new(apps, listed, |app| kind.starts(app));
        Self {
            directory: Arc::new(directory),
            agents: agents.collect(),
            roles,
            stopped,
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
        Principal::App(app).is_for(&self.roles) && !self.is_stopped(&app.id)
    }

    /// Whether its user stopped the agent `id`.
    pub(super) fn is_stopped(&self, id: &AppId) -> bool {
        self.stopped.contains(id)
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

    /// The runtime on a computer where machine policy says what of agents the user approves, and
    /// whether they may allow an agent something until they sign out.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn with_approvals(mut self, policies: &Policies) -> Self {
        self.kind.approving.reads = match policies.agent_approvals() {
            AgentApprovals::Change => false,
            AgentApprovals::Read => true,
        };
        self.kind.approving.lasting = policies.agent_standing_grants();
        let admitted = self.with_has(Has::default());
        *lock(&self.admitted) = Arc::new(admitted);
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

    /// The apps that a call can open for the user: none that only joins the desk from outside.
    pub(super) fn launchable(&self) -> impl Iterator<Item = &App> {
        self.apps().filter(|app| !app.source.joins())
    }

    /// Has the desk be as a user with `roles` has it. Whether they are other roles than before.
    pub(super) fn set_roles(&self, roles: &BTreeSet<String>) -> bool {
        self.change_admitted(|had| {
            (had.roles != *roles).then(|| (roles.clone(), had.stopped.clone()))
        })
    }

    /// Has the desk be without `agent` until it ends. False if it is already, or has no such agent.
    pub(super) fn set_stopped(&self, agent: &AppId) -> bool {
        self.change_admitted(|had| {
            let runs = had.agents.contains_key(agent) && !had.is_stopped(agent);
            runs.then(|| {
                let mut stopped = had.stopped.clone();
                stopped.insert(agent.clone());
                (had.roles.clone(), stopped)
            })
        })
    }

    /// Has the desk be as `change` makes it, if it does. Held from reading what it is to writing what
    /// it becomes, so no change is lost.
    fn change_admitted(&self, change: impl FnOnce(&Admitted) -> Option<Has>) -> bool {
        let mut admitted = lock(&self.admitted);
        let Some(has) = change(&admitted) else {
            return false;
        };
        let next = self.with_has(has);
        *admitted = Arc::new(next.with_team(&self.team, self.theme.as_ref()));
        true
    }

    /// The desk as a user has it.
    pub(super) fn with_has(&self, has: Has) -> Admitted {
        let (manifest, modules) = (&self.manifest, &self.all_modules);
        Admitted::new(manifest, modules, has, self.kind)
    }

    /// The signed-in user has other apps or modules than before: the windows and programs of the
    /// apps they lost close, and every module starts again, as its page may show what the desk had.
    pub(super) fn readmit(&self) {
        self.close_lost();
        self.open_modules();
        self.refresh_keys();
        self.retext();
    }

    /// Closes the windows of the apps that the desk no longer has for its user, and ends their
    /// programs' connections.
    pub(super) fn close_lost(&self) {
        let admitted = self.admitted();
        let lost = self.instances_of(|app| !admitted.has(app));
        for instance in &lost {
            self.registry().close(instance);
        }
        self.close_windows(&lost);
        self.drop_clients(false);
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

#[cfg(test)]
mod tests {
    use serde_json::json;
    use url::Url;

    use super::{Approving, DeskKind};

    #[test]
    fn the_agent_starts_only_what_can_then_get_what_it_is_started_for() {
        let native = |id: &str, runs| {
            json!({ "appId": id, "title": id, "type": "native", "details": { "path": "a.exe" },
                "native": runs })
        };
        let web = json!({ "appId": "chart", "title": "Chart", "type": "web",
            "details": { "url": "https://acme.example/" } });
        let apps = [
            web,
            native("risk", json!({ "fdc3": true })),
            native("excel", json!({})),
        ];
        let manifest = json!({ "platform": { "id": "d", "name": "D" }, "apps": apps }).to_string();
        let at = Url::parse("file:///desk/qordia.json").unwrap();
        let manifest = qordia_manifest::parse(manifest.as_bytes(), &at).unwrap();
        for (headless, bridged, expected) in [
            (false, true, vec!["chart", "risk", "excel"]),
            (false, false, vec!["chart", "excel"]),
            (true, true, vec![]),
        ] {
            let kind = DeskKind {
                headless,
                bridged,
                approving: Approving::by(true),
            };
            let started = manifest.apps().iter().filter(|app| kind.starts(app));
            let started: Vec<&str> = started.map(|app| app.id.as_str()).collect();
            assert_eq!(
                started, expected,
                "headless: {headless}, bridged: {bridged}"
            );
        }
    }
}
