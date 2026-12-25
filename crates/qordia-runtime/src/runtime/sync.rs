//! Keeping the user's documents the same on this computer and in the desk's state service.

use core::time::Duration;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use qordia_auth::{AccessToken, desk_scopes};
use qordia_core::backoff;
use qordia_manifest::RemoteState;
use qordia_types::state_v1::Capabilities;
use qordia_workspace::{
    Place, SettingKey, SettingOf, StateKey, StateStore, StoreError, SyncedKind, UserKey, sync,
};

use super::Runtime;
use super::answers::Answer;
use crate::state::StateService;

/// How often the desk looks for changes that nobody told it of.
const EVERY: Duration = Duration::from_mins(1);
/// How long the desk waits after a sync, however much changes.
const PAUSE: Duration = Duration::from_secs(2);
/// How soon it tries again by itself after a failure. The waits double, up to [`EVERY`].
const RETRY: Duration = Duration::from_secs(4);
const RETRIES: usize = 4;
/// How long an access token may take.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(30);

/// A state service, opened for a user.
pub(super) struct Opened {
    pub(super) store: Box<dyn StateStore>,
    pub(super) about: Capabilities,
    pub(super) user: UserKey,
}

fn wake(due: &SyncSender<()>) {
    let _waits_already = due.try_send(());
}

impl Runtime {
    /// Syncs with the desk's state services for as long as the desk runs, if it has any, and whenever
    /// `due` hears. Each has a thread of its own, so that one which does not answer holds up no other.
    /// This blocks.
    pub fn keep_synced(&self, due: &Receiver<()>) {
        let Some(sync) = &self.ports.sync else {
            return;
        };
        let ended = &AtomicBool::new(false);
        thread::scope(|scope| {
            let start = |(index, service)| {
                let (tell, due) = sync_channel(1);
                let changed = tell.clone();
                let thread = thread::Builder::new().name("qordia-sync".to_owned());
                let keep = move || self.keep_synced_with(index, service, &changed, &due, ended);
                let started = thread.spawn_scoped(scope, keep);
                let failed = |error: &_| tracing::error!(%error, "cannot start to sync");
                started.inspect_err(failed).ok().map(|_| tell)
            };
            let wakes: Vec<_> = sync.services.iter().enumerate().filter_map(start).collect();
            for () in due {
                wakes.iter().for_each(wake);
            }
            ended.store(true, Ordering::Release);
            wakes.iter().for_each(wake);
        });
    }

    /// Syncs with one service, the one at `index`, whenever `due` hears, of a change there through
    /// `changed` too, until the desk has `ended`.
    fn keep_synced_with(
        &self,
        index: usize,
        service: &(RemoteState, Arc<dyn StateService>),
        changed: &SyncSender<()>,
        due: &Receiver<()>,
        ended: &AtomicBool,
    ) {
        let mut retries = None;
        loop {
            let done = self.sync_with(index, service, changed);
            if let Err(error) = &done
                && retries.is_none()
            {
                tracing::warn!(%error, url = %service.0.url, "cannot sync with a state service");
            }
            retries = done
                .err()
                .map(|_| retries.unwrap_or_else(|| backoff(RETRY, RETRIES)));
            let wait = retries.as_mut().and_then(Iterator::next);
            self.pause(index, PAUSE);
            let _none_in_time = due.recv_timeout(wait.unwrap_or(EVERY));
            if ended.load(Ordering::Acquire) {
                return;
            }
        }
    }

    /// Syncs the user's documents once, with one service after another.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when a state service cannot be reached, or refuses the user or a place. The
    /// others have synced all the same.
    pub fn sync(&self) -> Result<(), StoreError> {
        let mut done = Ok(());
        if let Some(sync) = &self.ports.sync {
            for (index, service) in sync.services.iter().enumerate() {
                done = done.and(self.sync_with(index, service, &sync.due));
            }
        }
        done
    }

    /// Syncs what one service, the one at `index`, keeps of the user's documents once. `changed`
    /// hears of what changes there.
    fn sync_with(
        &self,
        index: usize,
        service: &(RemoteState, Arc<dyn StateService>),
        changed: &SyncSender<()>,
    ) -> Result<(), StoreError> {
        let last = self.owes_last_sync(index);
        let done = self.sync_documents(service, changed);
        // What changed meanwhile syncs too, in the next.
        if let Some(since) = last
            && !matches!(done, Ok(true))
        {
            self.did_last_sync(index, since);
        }
        done.map(drop)
    }

    /// Syncs the documents. Returns whether more changed meanwhile.
    fn sync_documents(
        &self,
        (remote, service): &(RemoteState, Arc<dyn StateService>),
        changed: &SyncSender<()>,
    ) -> Result<bool, StoreError> {
        let has_layouts = remote.kinds.contains(&SyncedKind::Workspace);
        let user = match self.user() {
            Ok(user) => user,
            Err(error) => {
                if has_layouts {
                    self.refuse_changes(&error);
                }
                service.stop();
                return Ok(false);
            }
        };
        let opened = self.open_service(remote, &**service, changed);
        let opened = opened.inspect_err(|error| {
            if has_layouts {
                self.refuse_changes(error);
            }
        });
        let done = opened.and_then(|opened| {
            // The team's changes first, so the desk has them too.
            if has_layouts {
                self.make_changes(&opened)?;
            }
            self.sync_all(&opened, &remote.kinds)
        });
        if has_layouts {
            self.synced(&user);
        }
        done
    }

    /// Has the desk sync soon.
    pub(super) fn wake_sync(&self) {
        if let Some(sync) = &self.ports.sync {
            wake(&sync.due);
        }
    }

    fn open_service(
        &self,
        remote: &RemoteState,
        service: &dyn StateService,
        changed: &SyncSender<()>,
    ) -> Result<Opened, StoreError> {
        let (token, user) = self.service_token(remote)?;
        let (store, about) = service.open(token.clone())?;
        if remote.live && about.live {
            let desk = &self.manifest.platform().id;
            service.watch(desk, &token, changed.clone());
        }
        Ok(Opened { store, about, user })
    }

    fn sync_all(&self, opened: &Opened, kinds: &BTreeSet<SyncedKind>) -> Result<bool, StoreError> {
        let mut done = Ok(false);
        for place in Place::all_synced(&self.manifest.platform().id, &opened.user, kinds) {
            match self.sync_place(&place, &*opened.store, &opened.about.id) {
                Err(error) if error.is_down() => return Err(error),
                Err(error) => done = Err(error),
                Ok(again) => done = done.map(|more| more || again),
            }
        }
        done
    }

    /// An access token for the state service `remote`, and whose it is.
    fn service_token(&self, remote: &RemoteState) -> Result<(AccessToken, UserKey), StoreError> {
        let (answer, answered) = sync_channel(1);
        let reply = move |given| {
            let _gave_up = answer.try_send(given);
        };
        let user = self.get_token(desk_scopes(&remote.scopes), Box::new(reply));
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
    ) -> Result<bool, StoreError> {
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
        report.stopped.map_or(Ok(report.again), Err)
    }
}
