//! What the desk has for its user: the apps and modules that list no roles, and those that list one
//! of the user's. For anyone else the desk is as if they were not listed.

use std::collections::BTreeSet;
use std::sync::Arc;

use qordia_auth::Broker;
use qordia_core::lock;
use qordia_fdc3::Directory;
use qordia_manifest::{App, Manifest};
use qordia_modules::Registry;
use qordia_permissions::Principal;

use super::Runtime;
use super::answers::Reply;

/// The desk as a user with `roles` has it.
pub(super) struct Admitted {
    roles: BTreeSet<String>,
    /// The modules, and what they contribute together.
    pub(super) modules: Registry,
    /// What the desktop agent knows.
    pub(super) directory: Arc<Directory>,
}

impl Admitted {
    /// Of the apps of `manifest` and the `modules`, those a user with `roles` has.
    pub(super) fn new(manifest: &Manifest, modules: &Registry, roles: BTreeSet<String>) -> Self {
        let modules = modules.only(|loaded| Principal::Module(loaded).is_for(&roles));
        let apps = manifest.apps().iter();
        let apps = apps.filter(|app| Principal::App(app).is_for(&roles));
        let listed = modules.modules().iter().map(|loaded| &loaded.module);
        Self {
            directory: Arc::new(Directory::new(apps, listed)),
            roles,
            modules,
        }
    }

    pub(super) fn has(&self, app: &App) -> bool {
        Principal::App(app).is_for(&self.roles)
    }

    /// Whether it has the same apps and modules as `other`.
    pub(super) fn is_same_desk(&self, other: &Self) -> bool {
        core::ptr::eq(self, other)
            || (self.directory == other.directory && self.modules == other.modules)
    }
}

impl Runtime {
    /// What the desk has for its user now, until their windows have closed. With nobody signed in,
    /// what it has for everyone.
    pub(super) fn admitted(&self) -> Arc<Admitted> {
        Arc::clone(&lock(&self.admitted))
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
        let admitted = Admitted::new(&self.manifest, &self.all_modules, roles.clone());
        *lock(&self.admitted) = Arc::new(admitted);
        true
    }

    /// The signed-in user has other apps or modules than before: the windows of the apps they lost
    /// close, and every module starts again, as its page may show what the desk had.
    pub(super) fn readmit(&self) {
        let admitted = self.admitted();
        let lost = self.instances_of(|app| !admitted.has(app));
        for instance in &lost {
            self.registry().close(instance);
        }
        self.close_windows(&lost);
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
