//! The calls answered with a window or a native app, which wait for it to open.

use core::time::Duration;
use std::sync::MutexGuard;

use qordia_core::{InstanceId, Limit, Timestamp, lock};
use qordia_windows::{Window, WindowError};

use super::Runtime;
use super::answers::{Answer, Reply};
use crate::error::{RuntimeError, to_platform_error};

/// How long a call waits for a window to open, or a native app to start.
const OPEN_TIMEOUT: Duration = Duration::from_secs(30);

/// A call that waits for its instance to open.
pub(super) struct Waiting {
    pub(super) instance: InstanceId,
    reply: Reply,
    since: Timestamp,
}

impl Waiting {
    /// Gives the call its `answer`.
    fn answer(self, answer: Result<Answer, RuntimeError>) {
        (self.reply)(answer.map_err(|error| to_platform_error(&error)));
    }
}

impl Runtime {
    /// Gives `reply` the window of `instance`, once it is open.
    pub(super) fn describe(&self, instance: InstanceId, reply: Reply) {
        let call = self.waiting_call(instance, reply);
        let mut waiting = self.waiting();
        // Read with the waiting calls held, so a window that opens meanwhile is seen here or
        // finds the call waiting.
        let window = match self.registry().window(&call.instance) {
            Err(WindowError::StillOpening(_)) => match has_room(&waiting, &call.instance) {
                Ok(()) => return waiting.push(call),
                Err(full) => Err(full),
            },
            known => known.map_err(RuntimeError::from),
        };
        drop(waiting);
        let answer = window.and_then(|window| self.described(&window));
        call.answer(answer);
    }

    /// A call that waits from now until `instance` opens, for `reply`.
    pub(super) fn waiting_call(&self, instance: InstanceId, reply: Reply) -> Waiting {
        Waiting {
            instance,
            reply,
            since: self.ports.clock.now(),
        }
    }

    /// Gives the waiting calls that are `done` their `answer`.
    pub(super) fn resume(
        &self,
        done: impl Fn(&Waiting) -> bool,
        answer: &Result<Answer, RuntimeError>,
    ) {
        let done: Vec<Waiting> = self.waiting().extract_if(.., |call| done(call)).collect();
        for call in done {
            call.answer(answer.clone());
        }
    }

    /// What a call answers with for `window`.
    pub(super) fn described(&self, window: &Window) -> Result<Answer, RuntimeError> {
        let channel = self.channel_of(&window.instance);
        self.info(window, channel).map(Answer::Window)
    }

    /// Fails the calls that have waited too long.
    pub(super) fn expire_waiting(&self) {
        let now = self.ports.clock.now();
        self.resume(
            |call| now.saturating_since(call.since) >= OPEN_TIMEOUT,
            &Err(RuntimeError::OpenTimeout),
        );
    }

    /// The calls that wait. The registry may be read while they are held, but they are never taken
    /// while the registry is, nor held across a call to a port or a reply.
    pub(super) fn waiting(&self) -> MutexGuard<'_, Vec<Waiting>> {
        lock(&self.waiting)
    }
}

/// Whether one more call may wait for `instance`, beside those `waiting`.
pub(super) fn has_room(waiting: &[Waiting], instance: &InstanceId) -> Result<(), RuntimeError> {
    let others = waiting.iter().filter(|call| call.instance == *instance);
    Ok(Limit::CallsPerOpeningWindow.check(others.count() + 1)?)
}
