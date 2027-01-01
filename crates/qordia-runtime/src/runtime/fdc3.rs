//! The desktop agent's use cases: the page in an app window joins the agent and posts it FDC3
//! messages, and time passes for its timeouts. An instance the agent launches opens like any
//! app's window, or starts like any native app, under the id the agent chose. One whose page asks to
//! close closes like any other, and a program closes itself.

use std::sync::{Arc, MutexGuard};

use qordia_core::{AppId, InstanceId, lock};
use qordia_fdc3::{Agent, Input, Launch, Outbox, Rejection, Ticket};
use qordia_manifest::AppSource;
use qordia_permissions::Principal;
use qordia_windows::WindowError;

use super::Runtime;
use super::opening::Start;
use crate::error::RuntimeError;

impl Runtime {
    /// `fdc3_connect`: the page in the window of `instance` joins the desktop agent, or joins
    /// it again after a reload, as the module or app whose window it is. It may connect before
    /// the host reports the window open.
    ///
    /// `attach` runs once the agent has taken the page, before anything is sent to it: there
    /// the host routes the instance's messages to the new page. It runs with the agent held,
    /// so no message for the page before a reload reaches the new one, and a window that
    /// closes meanwhile has either not joined yet or leaves after.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Window`] for an instance with no window, and [`RuntimeError::Agent`]
    /// when the agent refuses it, such as at its window cap. `attach` does not run then.
    pub fn fdc3_connect(
        &self,
        instance: &InstanceId,
        attach: impl FnOnce(),
    ) -> Result<(), RuntimeError> {
        let agent = self.agent();
        let app = self.fdc3_app_of(instance)?;
        let connected = Input::Connected {
            instance: instance.clone(),
            app,
        };
        self.give_agent(agent, connected, attach)?;
        self.trace_launch(instance);
        Ok(())
    }

    /// The app id FDC3 knows `instance` by: its window's module's id or app's, or the app of the
    /// program on the bridge it is.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Window`] when there is no such window or program.
    pub fn fdc3_app_of(&self, instance: &InstanceId) -> Result<AppId, RuntimeError> {
        Ok(self.whose(instance)?.app_id().clone())
    }

    /// `fdc3_post`: one FDC3 message, as JSON, from the page in the window of `instance`.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Agent`] for a message the agent cannot take, such as a malformed one
    /// or one from a page that has not connected. Nothing is sent back for it.
    pub fn fdc3_post(&self, instance: &InstanceId, json: &str) -> Result<(), RuntimeError> {
        self.fdc3_input(Input::Message {
            from: instance,
            json,
        })
    }

    /// `join_channel`: puts the app in the window of `target`, open or opening, or the program that
    /// `target` is, on the user channel `channel`, or on none, as a channel picker does for the user.
    /// It is checked with the agent held, so one that closes meanwhile has gone already or leaves
    /// after, and no pick outlives it.
    pub(super) fn join_channel(
        &self,
        target: &InstanceId,
        channel: Option<&str>,
    ) -> Result<(), RuntimeError> {
        self.user()?;
        let agent = self.agent();
        if !matches!(self.whose(target)?, Principal::App(_)) {
            return Err(WindowError::UnknownInstance(target.clone()).into());
        }
        let instance = target;
        let picked = Input::SetUserChannel { instance, channel };
        let outbox = self.feed(agent, picked, || {})?;
        self.fdc3_act(&outbox);
        Ok(())
    }

    /// Lets time pass for the desktop agent, which fails what has waited too long.
    pub(super) fn fdc3_tick(&self) {
        let ticked = self.fdc3_input(Input::Tick);
        debug_assert!(ticked.is_ok(), "the agent takes every tick");
    }

    /// Tells the desktop agent that the window or program of `instance` has gone, or never opened, and
    /// ends the intent choices it had a part in.
    pub(super) fn fdc3_gone(&self, instance: &InstanceId) {
        self.report(Input::Disconnected { instance });
        self.page_left(instance);
    }

    /// As [`Self::fdc3_gone`], for a page that failed in a window that stays, or the connection of a
    /// program that runs on: what takes its place starts on the user channel it was on.
    pub(super) fn fdc3_lost(&self, instance: &InstanceId) {
        self.report(Input::PageLost { instance });
        self.page_left(instance);
    }

    fn fdc3_input(&self, input: Input<'_>) -> Result<(), RuntimeError> {
        self.give_agent(self.agent(), input, || {})
    }

    /// Gives the held `agent` one input, which runs `attach` once the agent has taken it, then acts
    /// on what the agent asks for.
    pub(super) fn give_agent(
        &self,
        agent: MutexGuard<'_, Agent>,
        input: Input<'_>,
        attach: impl FnOnce(),
    ) -> Result<(), RuntimeError> {
        let outbox = self.feed(agent, input, attach)?;
        self.fdc3_act(&outbox);
        Ok(())
    }

    /// Tells the agent what came of something it asked for, or that a window went. It asks for
    /// nothing in return.
    pub(super) fn report(&self, input: Input<'_>) {
        let outbox = self.feed(self.agent(), input, || {});
        debug_assert!(
            outbox.is_ok_and(|o| {
                o.launches().is_empty() && o.closes().is_empty() && o.holds().is_empty()
            }),
            "a report makes the agent launch, close or hold something"
        );
    }

    /// Releases the broadcast held as `ticket`: delivers it, or refuses it. Then acts on what
    /// the agent asks for, as the app's requests that waited behind it are answered.
    pub(super) fn fdc3_release(&self, ticket: Ticket, deliver: bool) {
        let released = self.feed(self.agent(), Input::Release { ticket, deliver }, || {});
        debug_assert!(released.is_ok(), "the agent takes every release");
        if let Ok(outbox) = released {
            self.intercept(outbox.holds());
            self.launch_and_close(&outbox);
        }
    }

    /// Acts on what the agent asks for, once it is free: the interceptors see the broadcasts it
    /// holds, windows open and close, and the broadcasts whose chains are over are released.
    fn fdc3_act(&self, outbox: &Outbox) {
        self.intercept(outbox.holds());
        self.launch_and_close(outbox);
        self.release_due();
    }

    /// Starts the instances the agent launched, and closes the windows it wants closed. One that
    /// cannot start leaves the agent, which fails what waited on it.
    fn launch_and_close(&self, outbox: &Outbox) {
        for launch in outbox.launches() {
            if let Err(error) = self.start_instance(launch) {
                tracing::warn!(app = %launch.app, by = %launch.by, %error, "an app did not open");
                // It never opened, so it had no page to leave.
                let instance = &launch.instance;
                self.report(Input::Disconnected { instance });
            }
        }
        for close in outbox.closes() {
            if self.ports.host.close(&close.instance).is_err() {
                self.report(Input::CloseFailed(close));
            }
        }
    }

    /// Opens the window of an instance the agent launched, or starts its program, under the id the
    /// agent chose.
    fn start_instance(&self, launch: &Launch) -> Result<(), RuntimeError> {
        let app = self.app(&launch.app)?;
        if let AppSource::Native(native) = &app.source {
            return self.launch_native(launch, native);
        }
        let instance = launch.instance.clone();
        self.registry().reserve_as(&app.id, instance)?;
        let by = self.agent_of(&launch.by);
        let start = Start {
            by,
            ..Start::default()
        };
        self.open_window(app, &launch.instance, start)
    }

    /// Gives the held agent one input, runs `attach`, then delivers what the agent sends. The agent
    /// holds broadcasts while an interceptor listens, and asks the rules of the desk's agents. Once
    /// it lets the agent go, it keeps the spans of what the agent took and sent, and tells of what
    /// the desk's agents did and of the windows and programs now on another user channel.
    /// Returns what the agent asks for.
    fn feed(
        &self,
        mut agent: MutexGuard<'_, Agent>,
        input: Input<'_>,
        attach: impl FnOnce(),
    ) -> Result<Outbox, Rejection> {
        let (noted, traced) = (self.noted_input(&agent, &input), self.traced(&input));
        agent.hold_broadcasts(self.holds_broadcasts());
        let start = self.ports.clock.now();
        let rules = self.agent_rules(start, &input);
        let handled = agent.handle(start, &*self.ports.ids, &rules, input);
        self.record_input(noted, handled.as_ref().err());
        let mut outbox = handled?;
        let happened = rules.settle(&mut outbox);
        attach();
        self.deliver(&outbox);
        drop(agent);
        self.trace(traced, start, &outbox);
        self.tell_of_agents(happened);
        self.channels_changed(outbox.channels_changed());
        Ok(outbox)
    }

    /// The agent, held while it takes one input and its messages go to the transport, so each
    /// instance gets them in the order the agent sent them. `Transport::send` never blocks or
    /// calls back. The registry may be read while it is held, but it is never taken while the
    /// registry or the broker is, nor held across a call to any other port. It knows the apps and
    /// modules the desk has for its user now.
    pub(super) fn agent(&self) -> MutexGuard<'_, Agent> {
        let mut agent = lock(&self.agent);
        agent.set_directory(Arc::clone(&self.admitted().directory));
        agent
    }
}
