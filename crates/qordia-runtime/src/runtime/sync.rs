//! Keeping the user's documents the same on this computer and in the desk's state service.

use core::time::Duration;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

use qordia_auth::{AccessToken, state_scopes};
use qordia_core::backoff;
use qordia_manifest::RemoteState;
use qordia_types::state_v1::Capabilities;
use qordia_workspace::{
    Place, SettingKey, SettingOf, StateKey, StateStore, StoreError, UserKey, sync,
};

use super::Runtime;
use super::answers::Answer;
use crate::state::StateSync;

/// How often the desk looks for changes that nobody told it of.
const EVERY: Duration = Duration::from_mins(1);
/// How long the desk waits after a sync, however much changes.
const PAUSE: Duration = Duration::from_secs(2);
/// How soon it tries again by itself after a failure. The waits double, up to [`EVERY`].
const RETRY: Duration = Duration::from_secs(4);
const RETRIES: usize = 4;
/// How long an access token may take.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(30);

/// The state service, opened for a user.
pub(super) struct Opened {
    pub(super) store: Box<dyn StateStore>,
    pub(super) about: Capabilities,
    pub(super) user: UserKey,
}

impl Runtime {
    /// Syncs with the desk's state service for as long as the desk runs, if it has one, and whenever
    /// `due` hears. This blocks, so it has a thread of its own.
    pub fn keep_synced(&self, due: &Receiver<()>) {
        if self.ports.sync.is_none() {
            return;
        }
        let mut retries = None;
        loop {
            let done = self.sync();
            if let Err(error) = &done
                && retries.is_none()
            {
                tracing::warn!(%error, "cannot sync with the state service");
            }
            retries = done
                .err()
                .map(|_| retries.unwrap_or_else(|| backoff(RETRY, RETRIES)));
            let wait = retries.as_mut().and_then(Iterator::next);
            thread::sleep(PAUSE);
            let _timeout = due.recv_timeout(wait.unwrap_or(EVERY));
        }
    }

    /// Syncs the user's documents once.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the state service cannot be reached, or refuses the user or a place.
    pub fn sync(&self) -> Result<(), StoreError> {
        let (Some(sync), Some(remote)) = (&self.ports.sync, &self.manifest.state().remote) else {
            return Ok(());
        };
        let user = match self.user() {
            Ok(user) => user,
            Err(error) => {
                self.refuse_changes(&error);
                sync.service.stop();
                return Ok(());
            }
        };
        let opened = self.open_service(sync, remote);
        let opened = opened.inspect_err(|error| self.refuse_changes(error));
        // The team's changes first, so the desk has them too.
        let done = opened.and_then(|opened| {
            self.make_changes(&opened)?;
            self.sync_all(&opened)
        });
        self.synced(&user);
        done
    }

    /// Has the desk sync soon.
    pub(super) fn wake_sync(&self) {
        if let Some(sync) = &self.ports.sync {
            let _waits_already = sync.due.try_send(());
        }
    }

    fn open_service(&self, sync: &StateSync, remote: &RemoteState) -> Result<Opened, StoreError> {
        let (token, user) = self.service_token(remote)?;
        let (store, about) = sync.service.open(token.clone())?;
        if remote.live && about.live {
            let desk = &self.manifest.platform().id;
            sync.service.watch(desk, &token, sync.due.clone());
        }
        Ok(Opened { store, about, user })
    }

    fn sync_all(&self, opened: &Opened) -> Result<(), StoreError> {
        let mut done = Ok(());
        for place in Place::all_synced(&self.manifest.platform().id, &opened.user) {
            match self.sync_place(&place, &*opened.store, &opened.about.id) {
                Err(error) if error.is_down() => return Err(error),
                Err(error) => done = Err(error),
                Ok(()) => {}
            }
        }
        done
    }

    /// An access token for the state service, and whose it is.
    fn service_token(&self, remote: &RemoteState) -> Result<(AccessToken, UserKey), StoreError> {
        let (answer, answered) = sync_channel(1);
        let reply = move |given| {
            let _gave_up = answer.try_send(given);
        };
        let user = self.get_token(state_scopes(remote), Box::new(reply));
        let why = match answered.recv_timeout(TOKEN_TIMEOUT) {
            Ok(Ok(Answer::Token(token))) => return Ok((token, user)),
            Ok(Err(error)) => error.message,
            _ => "it took too long".to_owned(),
        };
        Err(StoreError::Unavailable(format!("no access token: {why}")))
    }

    fn sync_place(
        &self,
        place: &Place,
        there: &dyn StateStore,
        service: &str,
    ) -> Result<(), StoreError> {
        let report = sync(place, &*self.documents.store, there, service);
        let mut keys = false;
        for key in report.changed {
            if let Some(at) = SettingKey::at(place.clone(), key.clone()) {
                match at.of() {
                    SettingOf::Command(_) => keys = true,
                    SettingOf::Module { .. } => self.setting_changed(&at),
                }
            } else if let Some(at) = StateKey::at(place.clone(), key) {
                self.state_changed(&at);
            }
        }
        // Once for all the keys that changed.
        if keys {
            self.refresh_keys();
        }
        if let Some((key, error)) = report.refused.first() {
            tracing::warn!(%key, %error, "a document does not sync");
        }
        if report.again {
            self.wake_sync();
        }
        report.stopped.map_or(Ok(()), Err)
    }
}
