//! How a program joins the desk over the bridge: as an instance of an app of `type` `other`, or as
//! the program of an extension that the desk started.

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

impl Runtime {
    /// `bridge_join`: a program on the bridge joins the desktop agent as an instance of `app`,
    /// which must be an app of `type` `other` that the desk has for its user, or as the extension
    /// `app`, whose program the desk started and which has not joined yet. `attach` runs with
    /// the new instance once the agent has taken it, before anything is sent to it: there the
    /// bridge routes the instance's messages to the program. Returns the instance, and its metadata
    /// as `getInfo` would tell it. Each join, and each refusal, has an audit record.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Auth`] when nobody is signed in, [`RuntimeError::UnknownApp`] for an app
    /// the desk does not have for its user, [`RuntimeError::InWindows`] for one that opens in
    /// windows, a cap from [`Limit`] such as [`Limit::BridgeClients`], or [`RuntimeError::Agent`]
    /// when the agent refuses it. `attach` may have run: the bridge then forgets the instance.
    pub fn bridge_join(
        &self,
        app: &AppId,
        attach: impl FnOnce(&InstanceId),
    ) -> Result<(InstanceId, AppMetadata), RuntimeError> {
        match self.join_client(app, attach) {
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
        attach: impl FnOnce(&InstanceId),
    ) -> Result<(InstanceId, AppMetadata, Principal<'_>), RuntimeError> {
        self.user()?;
        let (mut metadata, who) = self.joining(app)?;
        let member = match who {
            Principal::App(_) => Member::App,
            Principal::Module(_) => Member::Extension,
        };
        let instance = InstanceId::generate(&*self.ports.ids);
        metadata.instance_id = Some(instance.to_string());
        {
            // Under the lock, so a sign-out that comes meanwhile finds the program.
            let mut clients = self.clients();
            let user = self.user()?;
            Limit::BridgeClients.check(clients.len() + 1)?;
            // Last, as an extension's program joins once.
            if member == Member::Extension && !self.extension_joins(app, &instance, &user) {
                return Err(RuntimeError::UnknownApp(app.clone()));
            }
            let (app, gone, watching) = (app.clone(), false, false);
            clients.insert(
                instance.clone(),
                Client {
                    app,
                    member,
                    user,
                    gone,
                    watching,
                },
            );
        }
        let connected = Input::Connected {
            instance: instance.clone(),
            app: app.clone(),
        };
        let joined = self.give_agent(self.agent(), connected, || attach(&instance));
        // The user may have signed out, or lost the app, before the bridge knew the program.
        let joined = joined.and_then(|()| self.still_here(&instance, app, member));
        if let Err(error) = joined {
            self.bridge_left(&instance);
            return Err(error);
        }
        if member == Member::Extension {
            tracing::info!(module = %app, "an extension joined the desk");
        }
        Ok((instance, metadata, who))
    }

    /// Whose the program that joins as `id` is, and how FDC3 describes it, without its instance.
    fn joining(&self, id: &AppId) -> Result<(AppMetadata, Principal<'_>), RuntimeError> {
        let who = self.member(id);
        let who = who.ok_or_else(|| RuntimeError::UnknownApp(id.clone()))?;
        let metadata = match who {
            Principal::App(app) if app.source.has_windows() => {
                return Err(RuntimeError::InWindows(app.id.clone()));
            }
            Principal::App(app) => {
                let mut metadata = qordia_fdc3::app_metadata(app);
                let wait = approval_wait(app).as_secs() * 1_000;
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
            _ => Err(RuntimeError::UnknownApp(id.clone())),
        }
    }

    /// Whether the program `instance` of `app`, the `member` it is, is on the desk still, for a
    /// user who has it.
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
