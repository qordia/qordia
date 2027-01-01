//! Programs on the desk's local bridge: apps of `type` `other`, native apps that speak FDC3 (see
//! `runtime/natives.rs`), and the desk's extensions, which the desk starts (see
//! `runtime/extensions.rs`). One joins the desktop agent as a window's page
//! does, for the user signed in then, and leaves it when its connection ends. Once that user signs
//! out, or loses its app or extension, the program is gone from the desk at once, and the bridge
//! ends its connection. The agent's messages and the desk's events reach it through the bridge,
//! and everything else's through its own port.

use std::collections::BTreeMap;
use std::sync::MutexGuard;

use core::num::NonZeroU64;
use qordia_audit::{Event as Audited, Failure};
use qordia_auth::AuthError;
use qordia_core::{AppId, ErrorCode, InstanceId, lock};
use qordia_fdc3::{AgentMessage, Input, Outbox, Transport};
use qordia_permissions::{Command, Principal, check_bridge};
use qordia_types::choice_requested_v1::ChoiceProgram;
use qordia_windows::WindowError;
use qordia_workspace::UserKey;

use super::agents::Sent;
use super::choices::IntentChoice;
use super::{Answer, Runtime};
use crate::error::{RuntimeError, to_platform_error};
use crate::events::{Bridge, Event};

mod joining;

pub use self::joining::Joining;

/// What a program on the bridge is on the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Member {
    /// An instance of an app of `type` `other`, or of a native one.
    App,
    /// The program of an extension.
    Extension,
}

/// A program on the bridge: an instance of its app, or an extension, for the user signed in as it
/// joined.
pub(super) struct Client {
    /// Its app's id, or its extension's.
    app: AppId,
    member: Member,
    user: UserKey,
    /// Whether that user has signed out or lost the app, so the program is gone from the desk
    /// while its connection ends.
    gone: bool,
    /// Whether it hears the desk's events (`watch_events`).
    watching: bool,
}

/// The programs on the bridge, by instance. Taken after the agent, never before, and held only to
/// read or write them, while the agent's messages are routed, or while the session or extensions
/// are read.
pub(super) type Clients = BTreeMap<InstanceId, Client>;

impl Runtime {
    /// `bridge_post`: one FDC3 message, as JSON, from the program `instance`. Once the program is
    /// gone from the desk, the agent takes no more from it. One from an agent's program that the user
    /// has yet to let in waits for them.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Window`] for a program gone from the desk, and [`RuntimeError::Agent`] for a
    /// message the agent cannot take. Nothing is sent back for it.
    pub fn bridge_post(&self, instance: &InstanceId, json: &str) -> Result<(), RuntimeError> {
        if self.at_door(instance) {
            self.knock(instance, Sent::Message(json.to_owned()));
            return Ok(());
        }
        self.program_message(instance, json)
    }

    /// As [`Self::bridge_post`], for a program that is on the desk.
    pub(super) fn program_message(
        &self,
        instance: &InstanceId,
        json: &str,
    ) -> Result<(), RuntimeError> {
        let agent = self.agent();
        if !self.here(instance) {
            return Err(WindowError::UnknownInstance(instance.clone()).into());
        }
        self.give_agent(
            agent,
            Input::Message {
                from: instance,
                json,
            },
            || {},
        )
    }

    /// Gives the desktop agent a message that the desk made for `instance`, a program on the bridge or a
    /// page. It does not wait at the door, as what the program asked for has had its turn there.
    pub(super) fn post(&self, instance: &InstanceId, json: &str) -> Result<(), RuntimeError> {
        let is_program = self.clients().contains_key(instance);
        if is_program {
            self.program_message(instance, json)
        } else {
            self.fdc3_post(instance, json)
        }
    }

    /// `bridge_left`: the connection of the program `instance` has ended. It leaves the agent, and
    /// what it waited on ends. A native app that runs still may join again as the same instance, on the
    /// user channel that it was on.
    pub fn bridge_left(&self, instance: &InstanceId) {
        let Some(client) = self.clients().remove(instance) else {
            return;
        };
        if self.is_native(instance) {
            self.fdc3_lost(instance);
        } else {
            self.fdc3_gone(instance);
        }
        if client.member == Member::Extension {
            self.extension_left(&client.app, instance);
        }
    }

    /// The program of the native app `app` that ran as `instance` has ended, so the instance is no more.
    /// What the program started on its own may be connected as it still.
    pub(super) fn program_ended(&self, instance: &InstanceId, app: AppId) {
        self.turn_away(instance, &RuntimeError::NotRunning(app));
        self.fdc3_gone(instance);
    }

    /// `bridge_refused`: a program the bridge refused, as `code` and `reason` say, claiming `app` if
    /// it got so far. The record never holds the secret it gave.
    pub fn bridge_refused(&self, app: Option<&AppId>, code: ErrorCode, reason: &str) {
        let why = Failure { code, reason };
        let refused = Audited::BridgeRejected { app, why };
        self.ports.audit.record(&refused);
    }

    /// Sends away every program on the bridge once the user has signed out, or else those whose
    /// app or extension the user no longer has: each is gone from the desk at once, and the bridge
    /// ends its connection, which it reports as it comes. The broker may be held.
    pub(super) fn drop_clients(&self, signed_out: bool) {
        let why = |client: &Client| {
            if signed_out {
                Some(AuthError::NotSignedIn.into())
            } else {
                self.admits(&client.app, client.member).err()
            }
        };
        let mut clients = self.clients();
        let here = clients.iter_mut().filter(|(_, client)| !client.gone);
        let gone: Vec<(InstanceId, RuntimeError)> = here
            .filter_map(|(instance, client)| {
                let why = why(client)?;
                client.gone = true;
                Some((instance.clone(), why))
            })
            .collect();
        drop(clients);
        let Some(bridge) = &self.ports.bridge else {
            return;
        };
        for (instance, error) in gone {
            bridge.disconnect(&instance, &to_platform_error(&error));
        }
    }

    /// The program `instance` is gone from the desk from now on. Whether it was there.
    pub(super) fn dismiss(&self, instance: &InstanceId) -> bool {
        let mut clients = self.clients();
        let client = clients.get_mut(instance).filter(|client| !client.gone);
        client.map(|client| client.gone = true).is_some()
    }

    /// Publishes `event` to `audience`: through the bridge to the programs among it, and to the
    /// pages of the rest.
    pub(super) fn publish_event(&self, event: &Event, audience: &[InstanceId]) {
        let Some(bridge) = &self.ports.bridge else {
            return self.ports.events.publish(event, audience);
        };
        let clients = self.clients();
        if !audience
            .iter()
            .any(|instance| clients.contains_key(instance))
        {
            drop(clients);
            return self.ports.events.publish(event, audience);
        }
        let (mut pages, mut programs) = (Vec::new(), Vec::new());
        for instance in audience {
            match clients.get(instance) {
                None => pages.push(instance.clone()),
                Some(client) if client.watching && !client.gone => programs.push(instance.clone()),
                Some(_) => {}
            }
        }
        drop(clients);
        self.ports.events.publish(event, &pages);
        if !programs.is_empty() {
            bridge.publish(event, &programs);
        }
    }

    /// `watch_events` from the program `me`: from now on, the desk's events that it may hear of
    /// reach it through the bridge. A page watches through its own channel, never through here.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::BadCall`] for anything but a program on the bridge.
    pub(super) fn bridge_watch(&self, me: &InstanceId) -> Result<Answer, RuntimeError> {
        let mut clients = self.clients();
        let client = clients.get_mut(me).filter(|client| !client.gone);
        let client = client
            .ok_or_else(|| RuntimeError::BadCall("`watch_events` is not a call".to_owned()))?;
        client.watching = true;
        Ok(Answer::Passed)
    }

    /// Delivers what the agent sends: to the programs on the bridge through it, and to every other
    /// instance through the transport.
    pub(super) fn deliver(&self, outbox: &Outbox) {
        let Some(bridge) = self.ports.bridge.as_deref() else {
            return outbox.deliver(&*self.ports.transport);
        };
        let clients = self.clients();
        let windows = &*self.ports.transport;
        let clients = &clients;
        outbox.deliver(&Routes {
            windows,
            bridge,
            clients,
        });
    }

    /// The programs on the bridge whose app or extension `picks` accepts: of `user` only, when
    /// given.
    pub(super) fn clients_of(
        &self,
        user: Option<&UserKey>,
        picks: impl Fn(Principal<'_>) -> bool,
    ) -> Vec<InstanceId> {
        let clients = self.clients();
        let theirs = clients.iter().filter(|(_, client)| {
            let user = user.is_none_or(|user| client.user == *user);
            !client.gone && user && self.principal(client).is_some_and(&picks)
        });
        theirs.map(|(instance, _)| instance.clone()).collect()
    }

    /// The running program of each of `choices`, told apart from its app's others.
    pub(super) fn choice_programs(&self, choices: &[IntentChoice]) -> Vec<Option<ChoiceProgram>> {
        let clients = self.clients();
        let program = |choice: &IntentChoice| {
            let instance = choice.instance.as_ref()?;
            let app = &clients.get(instance).filter(|client| !client.gone)?.app;
            let mut its_apps = clients.iter().filter(|(_, c)| !c.gone && c.app == *app);
            let place = its_apps.position(|(other, _)| other == instance)?;
            Some(ChoiceProgram {
                instance_id: instance.to_string(),
                ordinal: NonZeroU64::new(u64::try_from(place).ok()?.saturating_add(1))?,
            })
        };
        choices.iter().map(program).collect()
    }

    /// Whose `instance` is: the module or app whose window it is, or the app or extension of the
    /// program on the bridge it is.
    pub(super) fn whose(&self, instance: &InstanceId) -> Result<Principal<'_>, RuntimeError> {
        match self.client_principal(instance) {
            Some(who) => Ok(who),
            None => self.owner_of(instance),
        }
    }

    /// Whose the program on the bridge as `me` is, which calls `command`: one that a program
    /// without a window may call.
    pub(super) fn bridge_caller(
        &self,
        me: &InstanceId,
        command: Command,
    ) -> Result<Principal<'_>, RuntimeError> {
        check_bridge(command)?;
        let who = self.client_principal(me);
        Ok(who.ok_or_else(|| WindowError::UnknownInstance(me.clone()))?)
    }

    /// The app or extension of the program on the bridge as `instance`, while it is on the desk.
    fn client_principal(&self, instance: &InstanceId) -> Option<Principal<'_>> {
        let clients = self.clients();
        let client = clients.get(instance).filter(|client| !client.gone)?;
        self.principal(client)
    }

    /// The app or extension of `client`.
    fn principal(&self, client: &Client) -> Option<Principal<'_>> {
        match client.member {
            Member::Extension => self.module_by(&client.app).map(Principal::Module),
            Member::App => self.manifest.app(&client.app).map(Principal::App),
        }
    }

    /// The user the program on the bridge as `instance` joined for.
    pub(super) fn client_user(&self, instance: &InstanceId) -> Option<UserKey> {
        Some(self.clients().get(instance)?.user.clone())
    }

    /// Whether the program on the bridge as `instance` is on the desk.
    fn here(&self, instance: &InstanceId) -> bool {
        self.clients()
            .get(instance)
            .is_some_and(|client| !client.gone)
    }

    fn clients(&self) -> MutexGuard<'_, Clients> {
        lock(&self.clients)
    }
}

/// Carries the agent's messages: through the bridge to the programs on it, gone or not, and
/// through the windows' transport to every other instance.
struct Routes<'a> {
    windows: &'a dyn Transport,
    bridge: &'a dyn Bridge,
    clients: &'a Clients,
}

impl Transport for Routes<'_> {
    fn send(&self, instance: &InstanceId, message: &AgentMessage) {
        if self.clients.contains_key(instance) {
            self.bridge.send(instance, message);
        } else {
            self.windows.send(instance, message);
        }
    }
}
