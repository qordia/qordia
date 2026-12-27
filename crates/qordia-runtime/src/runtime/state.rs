//! State that apps and modules keep, and that apps share.

use qordia_auth::AuthError;
use qordia_core::{InstanceId, lock};
use qordia_permissions::{Command, Principal, check_state};
use qordia_types::state_event_v1::{StateEvent, StateEventType, StateScope};
use qordia_workspace::{Key, Owner, StateKey, StateOf, UserKey};
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::answers::Answer;
use super::calls::read;
use crate::error::RuntimeError;
use crate::events::Event;

#[derive(Deserialize)]
struct Named {
    scope: Option<StateScope>,
    key: String,
}

#[derive(Deserialize)]
struct NewValue {
    value: Value,
    #[serde(default)]
    sensitive: bool,
}

/// The argument of `save_app_state`.
#[derive(Deserialize)]
struct Kept {
    state: Value,
}

impl Runtime {
    /// The calls of `me`, a window or program of `who`, about what is kept: state, the work of an
    /// app's window, and the desk's workspaces.
    pub(super) fn run_kept(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        name: Option<Key>,
        args: &Value,
    ) -> Result<Answer, RuntimeError> {
        match (command, who) {
            (Command::GetState | Command::SetState | Command::DeleteState, _) => {
                self.run_state(me, who, command, args)
            }
            (Command::SaveAppState, Principal::App(_)) => {
                self.save_app_state(me, read::<Kept>(args)?.state)
            }
            (Command::GetSavedState, Principal::App(_)) => Ok(self.saved_state(me)),
            _ => self.run_workspaces(me, command, name),
        }
    }

    /// `get_state`, `set_state` and `delete_state`, for `me`, an instance of `who`.
    fn run_state(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: &Value,
    ) -> Result<Answer, RuntimeError> {
        let at = self.state_key(me, who, args)?;
        match command {
            Command::GetState => return Ok(Answer::Value(self.documents.state(&at)?)),
            Command::SetState => {
                let NewValue { value, sensitive } = read(args)?;
                let now = self.ports.clock.now();
                self.documents.set_state(&at, value, sensitive, now)?;
            }
            Command::DeleteState => self.documents.remove_state(&at)?,
            other => {
                let why = format!("`{}` is not about state", other.name());
                return Err(RuntimeError::BadCall(why));
            }
        }
        self.state_changed(&at);
        Ok(Answer::Passed)
    }

    /// The state that `args` names, of `who`.
    fn state_key(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        args: &Value,
    ) -> Result<StateKey, RuntimeError> {
        let Named { scope, key } = read(args)?;
        let scope = scope.unwrap_or(StateScope::App);
        check_state(who, scope)?;
        let user = self.user_of(me)?;
        let desk = self.manifest.platform().id.clone();
        Ok(match who {
            Principal::App(app) => StateKey::new(desk, user, &app.key, scope, &key)?,
            Principal::Module(loaded) => {
                StateKey::of_module(desk, user, loaded.module.id.key(), &key)?
            }
        })
    }

    /// The user whose window or program `me` is, even once they have signed out, so apps and modules
    /// can save their work before they close.
    fn user_of(&self, me: &InstanceId) -> Result<UserKey, RuntimeError> {
        let user = lock(&self.owned).get(me).map(|owned| owned.user.clone());
        let user = user.or_else(|| self.client_user(me));
        Ok(user.ok_or(AuthError::NotSignedIn)?)
    }

    /// Tells the windows and programs that may use `at` what it has become.
    pub(super) fn state_changed(&self, at: &StateKey) {
        let (scope, name, of) = at.name();
        let may = |who: Principal<'_>| match (of, who) {
            (StateOf::Shared, _) => check_state(who, scope).is_ok(),
            (_, Principal::App(app)) => of == StateOf::App(app.key.as_str()),
            (_, Principal::Module(loaded)) => {
                of == StateOf::Module(loaded.module.id.key().as_str())
            }
        };
        let audience = match at.owner() {
            Owner::User(user) | Owner::TeamOf(user) => {
                let mut theirs = self.windows_of(user, may);
                theirs.extend(self.clients_of(Some(user), may));
                theirs
            }
            Owner::Team | Owner::Role(_) | Owner::Machine => {
                let mut all = self.audience(may);
                all.extend(self.clients_of(None, may));
                all
            }
        };
        // Each event reads the value in its turn, so the last one has the value that stays.
        let _turn = lock(&self.telling);
        let value = match self.documents.state(at) {
            Ok(value) => value,
            Err(error) => return tracing::warn!(%error, "cannot read state that changed"),
        };
        let event = StateEvent {
            type_: StateEventType::StateChanged,
            scope,
            key: name.to_owned(),
            value,
        };
        self.announce(&Event::State(event), &audience);
    }
}
