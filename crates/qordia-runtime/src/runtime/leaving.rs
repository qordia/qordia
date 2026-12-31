//! How the desk, or its user's session, ends: once what the user changed has synced, if the desk
//! syncs, as their next computer may need it before this one runs again.

use core::time::Duration;
use std::collections::BTreeSet;
use std::thread;

use qordia_auth::{AuthError, Input};
use qordia_core::{Limit, Timestamp, lock};
use qordia_workspace::UserKey;

use super::answers::{Answer, Reply};
use super::{AUDIT_WAIT, Runtime};
use crate::error::RuntimeError;

/// How long the state services have for the last sync when the user quits or signs out.
const LAST_SYNC: Duration = Duration::from_secs(3);
/// How long they have when the user logs off: Windows gives a program five seconds to end in all.
const AT_LOGOFF: Duration = Duration::from_secs(2);
/// How long the provider has then to hear that the user signed out.
const REVOKED: Duration = Duration::from_millis(250);

/// What ends after the last sync.
#[derive(Default)]
pub(super) struct Leaving {
    quits: bool,
    /// Who hears once the user is signed out, if they are about to be.
    signs_out: Option<Vec<Reply>>,
    /// When the last sync was asked for, and which services still owe it, by their index.
    syncing: Option<(Timestamp, BTreeSet<usize>)>,
    /// The host was told to end the desk.
    over: bool,
}

impl Leaving {
    /// When the last sync was asked for, while the service at `index` owes it.
    fn owes(&self, index: usize) -> Option<Timestamp> {
        let (since, left) = self.syncing.as_ref()?;
        left.contains(&index).then_some(*since)
    }

    /// Whether a service owes the last sync.
    fn syncs(&self) -> bool {
        let syncing = self.syncing.as_ref();
        syncing.is_some_and(|(_, left)| !left.is_empty())
    }
}

impl Runtime {
    /// Hides the desk's windows and saves the session, then ends the desk, after the last sync if it
    /// syncs.
    pub fn quit(&self) {
        // First, or a tick in between would find nothing to wait for.
        if let Some(user) = self.owner() {
            self.save(user, None);
        }
        lock(&self.leaving).quits = true;
        self.hide_desk();
        self.check_approvals();
    }

    /// The user starts the desk that they just quit, so it stays.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn stay(&self) {
        let mut leaving = lock(&self.leaving);
        if !leaving.quits || leaving.over {
            return;
        }
        leaving.quits = false;
        if leaving.signs_out.is_some() {
            return;
        }
        leaving.syncing = None;
        drop(leaving);
        self.arrange(false);
    }

    /// Signs the user out, if anyone is signed in: after the last sync, which takes their session, if
    /// the desk syncs. Its windows hide at once.
    pub fn sign_out(&self) {
        if self.ports.sync.is_none() || self.user().is_err() {
            return self.tell(Input::SignOut);
        }
        lock(&self.leaving).signs_out.get_or_insert_default();
        // The next start must not find it, however this one ends.
        if let Ok(broker) = self.broker() {
            self.clear(broker.entry());
        }
        self.hide_desk();
        self.check_approvals();
    }

    /// `sign_out`: signs the user out, and gives `reply` an answer once that is done.
    pub(super) fn sign_out_for(&self, reply: Reply) {
        self.sign_out();
        let mut leaving = lock(&self.leaving);
        if let Some(waiting) = &mut leaving.signs_out
            && Limit::PendingSaves.check(waiting.len() + 1).is_ok()
        {
            return waiting.push(reply);
        }
        drop(leaving);
        reply(Ok(Answer::Passed));
    }

    /// Whether the desk, or the user's session, is about to end.
    pub(super) fn is_leaving(&self) -> bool {
        let leaving = lock(&self.leaving);
        leaving.quits || leaving.signs_out.is_some()
    }

    /// Whether the user is about to be signed out.
    pub(super) fn is_signing_out(&self) -> bool {
        lock(&self.leaving).signs_out.is_some()
    }

    /// The user, while the desk is for them to see and use: no more once they quit or sign out, though
    /// what they changed still syncs. Windows may still open, as they stay hidden.
    ///
    /// # Errors
    ///
    /// As [`Self::user`].
    pub(super) fn viewer(&self) -> Result<UserKey, RuntimeError> {
        if self.is_leaving() {
            return Err(AuthError::NotSignedIn.into());
        }
        self.user()
    }

    /// Lets time pass for what ends.
    pub(super) fn leave(&self) {
        let waits = self.is_leaving() && !lock(&self.leaving).over;
        if !waits || self.is_saving() || !self.is_synced(LAST_SYNC) {
            return;
        }
        // If the user signed out and quit, a later tick quits, so that the provider hears of the one.
        if self.end_session() || self.waits_for_natives() {
            return;
        }
        let mut leaving = lock(&self.leaving);
        leaving.over = leaving.quits;
        let over = leaving.over;
        drop(leaving);
        if over {
            self.ports.host.quit();
        }
    }

    /// Signs the user out now, if they asked for it.
    fn end_session(&self) -> bool {
        let mut leaving = lock(&self.leaving);
        // Only one thread does: the broker it holds may wait for the event loop, which may be here.
        let Some(waiting) = leaving.signs_out.take() else {
            return false;
        };
        leaving.syncing = None;
        drop(leaving);
        self.tell(Input::SignOut);
        for reply in waiting {
            reply(Ok(Answer::Passed));
        }
        true
    }

    /// The run is ending. If the user did not quit, as when they log off, the session is saved with the
    /// state its pages gave last, and what the user changed syncs. Then the audit records and spans the
    /// desk holds are written and sent, for at most [`AUDIT_WAIT`] in all. This blocks.
    pub fn exiting(&self) {
        if !lock(&self.leaving).over {
            self.leave_now();
        }
        self.end_agents();
        let (telemetry, clock) = (self.ports.telemetry.as_deref(), &self.ports.clock);
        if let Some(telemetry) = telemetry {
            telemetry.end();
        }
        let started = clock.now();
        self.ports.audit.flush(AUDIT_WAIT);
        if let Some(telemetry) = telemetry {
            let waited = clock.now().saturating_since(started);
            telemetry.flush(AUDIT_WAIT.saturating_sub(waited));
        }
    }

    /// Saves the session, has it sync for at most [`AT_LOGOFF`], and signs the user out if they asked
    /// for it.
    fn leave_now(&self) {
        if let Some(user) = self.owner() {
            self.save_now(user);
        }
        if !self.is_synced(AT_LOGOFF) {
            self.wait_leaving(AT_LOGOFF, Leaving::syncs);
        }
        if self.end_session() {
            thread::sleep(REVOKED);
        }
    }

    /// Whether every state service has done the last sync, or has had `wait` to. The first call asks
    /// them to.
    fn is_synced(&self, wait: Duration) -> bool {
        let Some(sync) = self.ports.sync.as_ref().filter(|_| self.user().is_ok()) else {
            return true;
        };
        let now = self.ports.clock.now();
        let mut leaving = lock(&self.leaving);
        if let Some((since, left)) = &leaving.syncing {
            return left.is_empty() || now.saturating_since(*since) >= wait;
        }
        leaving.syncing = Some((now, (0..sync.services.len()).collect()));
        drop(leaving);
        self.last_sync.notify_all();
        self.wake_sync();
        false
    }

    /// Blocks while `waits`, for at most `wait`.
    fn wait_leaving(&self, wait: Duration, waits: impl Fn(&Leaving) -> bool) {
        let leaving = lock(&self.leaving);
        let waited = self
            .last_sync
            .wait_timeout_while(leaving, wait, |leaving| waits(leaving));
        drop(waited);
    }

    /// Blocks for `wait`, or until the service at `index` owes the last sync.
    pub(super) fn pause(&self, index: usize, wait: Duration) {
        self.wait_leaving(wait, |leaving| leaving.owes(index).is_none());
    }

    /// When the last sync was asked for, while the service at `index` owes it.
    pub(super) fn owes_last_sync(&self, index: usize) -> Option<Timestamp> {
        lock(&self.leaving).owes(index)
    }

    /// The service at `index` has done the last sync asked for at `since`, or could not.
    pub(super) fn did_last_sync(&self, index: usize, since: Timestamp) {
        if let Some((asked, left)) = &mut lock(&self.leaving).syncing
            && *asked == since
        {
            left.remove(&index);
        }
        self.last_sync.notify_all();
    }
}
