//! Changing the team's workspaces, on the desk's state service.

use core::fmt::Display;
use std::mem;

use qordia_audit::{Event, Identity};
use qordia_auth::AuthError;
use qordia_core::{Classify, Limit, lock};
use qordia_permissions::Command;
use qordia_types::workspace_v1::WorkspaceSnapshot;
use qordia_workspace::{Key, StoreError, TeamWorkspace, UserKey};

use super::Runtime;
use super::answers::{Answer, Reply};
use super::calls::need;
use super::sync::Opened;
use crate::error::{RuntimeError, to_platform_error};

/// A change to the team's workspaces, by a user.
pub(super) struct TeamChange {
    user: UserKey,
    /// The same, as audit records name them.
    identity: Option<Identity>,
    /// The role whose users the workspace is for, or none for everyone.
    role: Option<String>,
    name: Key,
    /// The workspace to publish, or none to take back the one that is there.
    snapshot: Option<WorkspaceSnapshot>,
}

impl Runtime {
    /// What `publish_workspace` and `unpublish_workspace` ask for. The state service decides whether
    /// the user may.
    pub(super) fn team_change(
        &self,
        command: Command,
        name: Option<Key>,
        role: Option<String>,
    ) -> Result<TeamChange, RuntimeError> {
        let ((user, identity), name) = (self.signed_in()?, need(name, "name")?);
        if self.ports.sync.is_none() {
            return Err(RuntimeError::NoPublishing);
        }
        let roles = self.manifest.auth().and_then(|auth| auth.roles.as_ref());
        let granted = |role: &String| roles.is_some_and(|roles| roles.grants.contains_key(role));
        if let Some(unknown) = role.as_ref().filter(|role| !granted(role)) {
            return Err(RuntimeError::UnknownRole(unknown.clone()));
        }
        let snapshot = if command == Command::PublishWorkspace {
            // Not the team's, which may be for a role and not for those this one is for.
            let own = self.layouts(user.clone()).own(&name)?;
            Some(own.ok_or_else(|| RuntimeError::NoWorkspace(name.clone()))?)
        } else {
            None
        };
        Ok(TeamChange {
            user,
            identity,
            role,
            name,
            snapshot,
        })
    }

    /// Has the next sync make `change`, as that has the service, and then tell `reply`.
    pub(super) fn change_team(&self, change: TeamChange, reply: Reply) {
        let mut waiting = lock(&self.team_changes);
        if let Err(error) = Limit::PendingSaves.check(waiting.len() + 1) {
            drop(waiting);
            return reply(Err(to_platform_error(&error)));
        }
        waiting.push((change, reply));
        drop(waiting);
        self.wake_sync();
    }

    /// Makes the changes that wait on the state service `opened`, until it is down.
    ///
    /// # Errors
    ///
    /// Why it is down, as those who asked for the rest hear too.
    pub(super) fn make_changes(&self, opened: &Opened) -> Result<(), StoreError> {
        if !opened.about.team_roles.unwrap_or_default() {
            self.refuse_changes(&RuntimeError::NoPublishing);
            return Ok(());
        }
        let mut waiting = mem::take(&mut *lock(&self.team_changes)).into_iter();
        while let Some((change, reply)) = waiting.next() {
            if change.user != opened.user {
                reply(Err(to_platform_error(&AuthError::NotSignedIn)));
                continue;
            }
            let made = self.make_change(change, opened);
            reply(match &made {
                Ok(()) => Ok(Answer::Passed),
                Err(error) => Err(to_platform_error(error)),
            });
            if let Err(error) = made
                && error.is_down()
            {
                refuse(waiting, &error);
                return Err(error);
            }
        }
        Ok(())
    }

    fn make_change(&self, change: TeamChange, opened: &Opened) -> Result<(), StoreError> {
        let (name, role) = (&change.name, change.role.as_deref());
        let workspace = TeamWorkspace {
            desk: &self.manifest.platform().id,
            role,
            name,
        };
        let Some(snapshot) = change.snapshot else {
            return workspace.unpublish(&*opened.store);
        };
        let now = self.ports.clock.now();
        workspace.publish(&*opened.store, snapshot, &self.documents.by, now)?;
        let name = name.as_str();
        let published = Event::WorkspacePublished { name, role };
        self.ports.audit.record_of(change.identity, &published);
        Ok(())
    }

    /// Tells those who asked for the changes that wait that they cannot be made, and why.
    pub(super) fn refuse_changes(&self, error: &(impl Classify + Display)) {
        let waiting = mem::take(&mut *lock(&self.team_changes));
        refuse(waiting, error);
    }
}

fn refuse(
    changes: impl IntoIterator<Item = (TeamChange, Reply)>,
    error: &(impl Classify + Display),
) {
    for (_, reply) in changes {
        reply(Err(to_platform_error(error)));
    }
}
