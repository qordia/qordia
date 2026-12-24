//! The calls answered with a window, which wait for it to open.

use core::time::Duration;
use std::sync::MutexGuard;

use qordia_core::{InstanceId, Limit, Timestamp, lock};
use qordia_windows::{Window, WindowError};

use super::Runtime;
use super::answers::{Answer, Reply};
use crate::error::{RuntimeError, to_platform_error};

/// How long a call waits for a window to open.
const OPEN_TIMEOUT: Duration = Duration::from_secs(30);

/// A call to describe a window that is still opening.
pub(super) struct Waiting {
    pub(super) instance: InstanceId,
    reply: Reply,
    since: Timestamp,
}

impl Runtime {
    /// Gives `reply` the window of `instance`, once it is open.
    pub(super) fn describe(&self, instance: InstanceId, reply: Reply) {
        let since = self.ports.clock.now();
        let call = Waiting {
            instance,
            reply,
            since,
        };
        let mut waiting = self.waiting();
        // Read with the waiting calls held, so a window that opens meanwhile is seen here or
        // finds the call waiting.
        let window = match self.registry().window(&call.instance) {
            Err(WindowError::StillOpening(_)) => {
                let others = waiting.iter().filter(|w| w.instance == call.instance);
                match Limit::CallsPerOpeningWindow.check(others.count() + 1) {
                    Ok(()) => return waiting.push(call),
                    Err(full) => Err(full.into()),
                }
            }
            known => known.map_err(RuntimeError::from),
        };
        drop(waiting);
        self.answer(call, window);
    }

    /// Answers the waiting calls that are `done`, with their window or why there is none.
    pub(super) fn resume(
        &self,
        done: impl Fn(&Waiting) -> bool,
        window: &Result<Window, RuntimeError>,
    ) {
        let done: Vec<Waiting> = self.waiting().extract_if(.., |call| done(call)).collect();
        for call in done {
            self.answer(call, window.clone());
        }
    }

    fn answer(&self, call: Waiting, window: Result<Window, RuntimeError>) {
        let info = window.and_then(|window| {
            let channel = self.channel_of(&window.instance);
            self.info(&window, channel)
        });
        let answer = info.map(Answer::Window);
        (call.reply)(answer.map_err(|error| to_platform_error(&error)));
    }

    /// Fails the calls that have waited too long for their window to open.
    pub(super) fn expire_waiting(&self) {
        let now = self.ports.clock.now();
        self.resume(
            |call| now.saturating_since(call.since) >= OPEN_TIMEOUT,
            &Err(RuntimeError::OpenTimeout),
        );
    }

    /// The calls waiting for a window to open. The registry may be read while they are held,
    /// but they are never taken while the registry is, nor held across a call to a port or a
    /// reply.
    fn waiting(&self) -> MutexGuard<'_, Vec<Waiting>> {
        lock(&self.waiting)
    }
}
