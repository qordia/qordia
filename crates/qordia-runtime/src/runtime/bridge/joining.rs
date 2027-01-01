//! How a program joins the desk over the bridge: as an instance of an app of `type` `other` or of a
//! native app, or as the program of an extension that the desk started.

use qordia_agents::{Program, Refusal};
use qordia_audit::Event as Audited;
use qordia_auth::AuthError;
use qordia_core::{AppId, Classify, InstanceId, Limit};
use qordia_fdc3::Input;
use qordia_permissions::Principal;
use qordia_types::fdc3::AppMetadata;

use super::super::Runtime;
use super::super::agents::approval_wait;
use super::super::protecting::audited_as;
use super::{Client, Member};
use crate::error::RuntimeError;

/// How a program asks to join the desk.
#[derive(Clone, Copy)]
pub struct Joining<'a> {
    /// The instance of a native app that the desk started the program as, if it has the secret of that.
    /// It may have joined before.
    pub instance: Option<&'a InstanceId>,
    /// Whether it says that it is an agent, so that the desk takes no other app for one.
    pub as_agent: bool,
    /// The path of its executable, followed by those of its parents, as far as anyone can tell. Looked
    /// up only for an agent's program.
    pub chain: &'a dyn Fn() -> Vec<String>,
}

impl Runtime {
    /// `bridge_join`: a program on the bridge joins the desktop agent as an instance of `app`,
    /// which must be an app of `type` `other`, or a native app that speaks FDC3, that the desk has for
    /// its user, or as the extension `app`, whose program the desk started and which has not joined yet.
    /// A program that the desk started as an instance of a native app joins as that one, in place of its
    /// connection before if it had one. `attach` runs with the instance once the agent has taken it,
    /// before anything is sent to it: there the bridge routes the instance's messages to the program. An
    /// agent's program joins the desktop agent later, once the user lets it in. Returns the instance, and
    /// its metadata as `getInfo` would tell it. Each join, and each refusal, has an audit record.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Auth`] when nobody is signed in, [`RuntimeError::UnknownApp`] for an app the desk
    /// does not have for its user, [`RuntimeError::Refused`] for an agent that they stopped,
    /// [`RuntimeError::JoinsNever`] for an app that no program joins as, [`RuntimeError::NotAnAgent`] for
    /// one that says it is an agent and is not, [`RuntimeError::NotRunning`] and
    /// [`RuntimeError::AnotherUser`] for an instance whose program has ended or is another user's, a cap
    /// from [`Limit`] such as [`Limit::BridgeClients`], or [`RuntimeError::Agent`] when the agent refuses
    /// it. `attach` may have run: the bridge then forgets the instance.
    pub fn bridge_join(
        &self,
        app: &AppId,
        joining: Joining<'_>,
        attach: impl FnOnce(&InstanceId),
    ) -> Result<(InstanceId, AppMetadata), RuntimeError> {
        match self.join_client(app, joining, attach) {
            Ok((instance, metadata, who)) => {
                let caller = audited_as(who, &instance);
                self.ports.audit.record(&Audited::BridgeConnected(caller));
                Ok((instance, metadata))
            }
            Err(error) => {
                self.bridge_refused(Some(app), error.code(), &error.to_string());
                Err(error)
            }
        }
    }

    fn join_client(
        &self,
        app: &AppId,
        joining: Joining<'_>,
        attach: impl FnOnce(&InstanceId),
    ) -> Result<(InstanceId, AppMetadata, Principal<'_>), RuntimeError> {
        let user = self.user()?;
        let (mut metadata, who) = self.joining(app)?;
        let (member, is_agent) = match who {
            Principal::App(app) => (Member::App, app.record.agent.is_some()),
            Principal::Module(_) => (Member::Extension, false),
        };
        if joining.as_agent && !is_agent {
            return Err(RuntimeError::NotAnAgent(app.clone()));
        }
        let instance = match joining.instance {
            Some(instance) => {
                self.runs_for(instance, app, &user)?;
                // The connection that it had before may be open still.
                self.turn_away(instance, &RuntimeError::JoinedAgain);
                self.bridge_left(instance);
                instance.clone()
            }
            None => InstanceId::generate(&*self.ports.ids),
        };
        metadata.instance_id = Some(instance.to_string());
        self.enlist(&instance, app, member)?;
        let joined = if is_agent {
            self.wait_at_door(&instance, app, Program::behind(&(joining.chain)()));
            attach(&instance);
            self.still_here(&instance, app, member)
        } else {
            self.join_agent(&instance, app, member, || attach(&instance))
        };
        if let Err(error) = joined {
            self.bridge_left(&instance);
            return Err(error);
        }
        if member == Member::Extension {
            tracing::info!(module = %app, "an extension joined the desk");
        }
        Ok((instance, metadata, who))
    }

    /// Notes the program `instance` of `app`, the `member` it is, for the user signed in now.
    fn enlist(
        &self,
        instance: &InstanceId,
        app: &AppId,
        member: Member,
    ) -> Result<(), RuntimeError> {
        // Under the lock, so a sign-out that comes meanwhile finds the program.
        let mut clients = self.clients();
        let user = self.user()?;
        Limit::BridgeClients.check(clients.len() + 1)?;
        // Last, as an extension's program joins once.
        if member == Member::Extension && !self.extension_joins(app, instance, &user) {
            return Err(RuntimeError::UnknownApp(app.clone()));
        }
        let last = clients.values().map(|client| client.joined).max();
        let client = Client {
            app: app.clone(),
            member,
            joined: last.map_or(0, |last| last.saturating_add(1)),
            user,
            gone: false,
            watching: false,
        };
        clients.insert(instance.clone(), client);
        Ok(())
    }

    /// Whose the program that joins as `id` is, and how FDC3 describes it, without its instance.
    fn joining(&self, id: &AppId) -> Result<(AppMetadata, Principal<'_>), RuntimeError> {
        let who = self.member(id);
        let who = who.ok_or_else(|| self.absent(id))?;
        let metadata = match who {
            Principal::App(app) if !app.source.may_join() => {
                return Err(RuntimeError::JoinsNever(app.id.clone()));
            }
            Principal::App(app) => {
                let mut metadata = qordia_fdc3::app_metadata(app);
                // The user may be asked to let it in, and then about what it does.
                let wait = 2 * approval_wait(app).as_secs() * 1_000;
                if wait > 0 {
                    // Its SDK waits that much longer for answers.
                    let wait = ("approvalWaitMs".to_owned(), wait.into());
                    metadata.instance_metadata.extend([wait]);
                }
                metadata
            }
            Principal::Module(loaded) => qordia_fdc3::module_metadata(&loaded.module),
        };
        Ok((metadata, who))
    }

    /// Whether the user has `id`, as the `member` it is.
    pub(super) fn admits(&self, id: &AppId, member: Member) -> Result<(), RuntimeError> {
        match (self.member(id), member) {
            (Some(Principal::App(_)), Member::App)
            | (Some(Principal::Module(_)), Member::Extension) => Ok(()),
            _ => Err(self.absent(id)),
        }
    }

    /// Why the user does not have `id`.
    pub(in crate::runtime) fn absent(&self, id: &AppId) -> RuntimeError {
        if self.admitted().is_stopped(id) {
            Refusal::Stopped.into()
        } else {
            RuntimeError::UnknownApp(id.clone())
        }
    }

    /// The program `instance` of `app`, the `member` it is, joins the desktop agent. `attach` runs once
    /// that has taken it.
    pub(in crate::runtime) fn join_agent(
        &self,
        instance: &InstanceId,
        app: &AppId,
        member: Member,
        attach: impl FnOnce(),
    ) -> Result<(), RuntimeError> {
        let connected = Input::Connected {
            instance: instance.clone(),
            app: app.clone(),
        };
        self.give_agent(self.agent(), connected, attach)?;
        self.still_here(instance, app, member)?;
        if member == Member::App {
            self.programs_changed();
        }
        Ok(())
    }

    /// Whether the program `instance` of `app`, the `member` it is, is on the desk still, for a user
    /// who has it: they may have signed out, or lost the app, as it joined.
    fn still_here(
        &self,
        instance: &InstanceId,
        app: &AppId,
        member: Member,
    ) -> Result<(), RuntimeError> {
        self.user()?;
        self.admits(app, member)?;
        if self.here(instance) {
            Ok(())
        } else {
            Err(AuthError::NotSignedIn.into())
        }
    }
}
