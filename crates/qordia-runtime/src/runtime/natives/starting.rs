//! How the desk starts a native app: for a call that opens it, or as the desktop agent launches it with a
//! context.

use qordia_core::{AppId, ErrorCode, InstanceId, lock};
use qordia_fdc3::Launch;
use qordia_manifest::{Native, Unfilled};
use qordia_workspace::UserKey;
use serde_json::Value;

use super::super::Runtime;
use super::super::answers::{Answer, Reply};
use super::super::describing::has_room;
use super::super::grouping::places_window;
use super::{Natives, Running};
use crate::error::{RuntimeError, to_platform_error};
use crate::processes::NotStarted;

impl Runtime {
    /// Who starts a native app, for a call that opens it with `args`.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::BadCall`] for `args` that place a window, [`RuntimeError::Headless`], and
    /// [`RuntimeError::Auth`] when nobody is signed in.
    pub(in super::super) fn starts_native(&self, args: &Value) -> Result<UserKey, RuntimeError> {
        if places_window(args)? {
            let why = "a native app places its own windows, so it opens with no other options";
            return Err(RuntimeError::BadCall(why.to_owned()));
        }
        self.opens_windows()?;
        self.viewer()
    }

    /// Has `native`, the app `app`, run for `user`, and gives `reply` it once it does: a new instance, or
    /// the one that runs, which comes to the front, if the desk runs one at a time.
    pub(in super::super) fn start_native(
        &self,
        user: UserKey,
        app: AppId,
        native: &Native,
        reply: Reply,
    ) {
        let mut natives = lock(&self.natives);
        let answer = match self.native_for(&mut natives, user, app, native) {
            Ok((instance, None)) => {
                let call = self.waiting_call(instance, reply);
                return self.waiting().push(call);
            }
            Ok((_, Some(answer))) => Ok(answer),
            Err(error) => Err(error),
        };
        drop(natives);
        reply(answer.map_err(|error| to_platform_error(&error)));
    }

    /// The instance that `native`, the app `app`, runs as for `user`, and what a call answers with for it, or
    /// `None` while it starts.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::NoNatives`], and [`RuntimeError::Core`] when as many run as may, or as many calls
    /// wait for it.
    fn native_for(
        &self,
        natives: &mut Natives,
        user: UserKey,
        app: AppId,
        native: &Native,
    ) -> Result<(InstanceId, Option<Answer>), RuntimeError> {
        let processes = self.processes()?;
        // One that closes as whoever started it left is not for the next user.
        let serves = |it: &Running| it.app == app && (!it.closes || it.user == user);
        let mut running = natives.running.iter().filter(|_| native.one);
        let running = running.find(|(instance, it)| serves(it) && processes.runs(instance));
        if let Some((instance, running)) = running {
            if running.path.is_none() {
                has_room(&self.waiting(), instance)?;
                return Ok((instance.clone(), None));
            }
            processes.front(instance);
            return Ok((instance.clone(), Some(self.started(&app, instance)?)));
        }
        let instance = InstanceId::generate(&*self.ports.ids);
        let starting = Running::of(app, user, native);
        natives.begin(processes, instance.clone(), native, starting)?;
        Ok((instance, None))
    }

    /// Starts `native` as the instance that the desktop agent launched, with the context that it is to
    /// have in its arguments if it takes that so.
    ///
    /// # Errors
    ///
    /// As [`Self::starts_native`] and [`Self::native_for`], [`RuntimeError::NotStarted`] for a context
    /// that may not fill the arguments and for a program that could not join the desk, and
    /// [`RuntimeError::RunsAlready`] for an app that runs, which the agent cannot reach, when the desk
    /// runs one at a time.
    pub(in super::super) fn launch_native(
        &self,
        launch: &Launch,
        native: &Native,
    ) -> Result<(), RuntimeError> {
        self.opens_windows()?;
        let user = self.viewer()?;
        let app = &launch.app;
        let given = self.given(launch, native)?;
        let processes = self.processes()?;
        if native.speaks_fdc3() && !processes.ready() {
            let why = "the desk's bridge is not open, so it could not join the desk";
            return Err(self.not_started(app, native, ErrorCode::Unavailable, why));
        }
        let mut natives = lock(&self.natives);
        let mut running = natives.running.iter().filter(|(_, it)| it.app == *app);
        if native.one && running.any(|(instance, _)| processes.runs(instance)) {
            return Err(RuntimeError::RunsAlready(app.clone()));
        }
        let starting = Running {
            handed: given.is_some(),
            ..Running::of(app.clone(), user, native)
        };
        let native = given.as_ref().unwrap_or(native);
        natives.begin(processes, launch.instance.clone(), native, starting)
    }

    /// `native` with the context that the desktop agent launched it with in its arguments. `None` when
    /// there is none, or it does not take that so.
    fn given(&self, launch: &Launch, native: &Native) -> Result<Option<Native>, RuntimeError> {
        let context = launch.context.as_ref().and_then(|it| it.0.as_object());
        match context.map(|it| native.given(it)) {
            Some(Ok(given)) => Ok(Some(given)),
            None | Some(Err(Unfilled::Type)) => Ok(None),
            Some(Err(why)) => {
                let (app, code) = (&launch.app, ErrorCode::InvalidInput);
                Err(self.not_started(app, native, code, &why.to_string()))
            }
        }
    }

    /// That the desk does not start `native`, the app `app`, as `code` and `reason` say, which it records.
    fn not_started(
        &self,
        app: &AppId,
        native: &Native,
        code: ErrorCode,
        reason: &str,
    ) -> RuntimeError {
        let why = NotStarted {
            code,
            reason: reason.to_owned(),
            path: native.path.to_string(),
        };
        self.native_refused(app, &why);
        RuntimeError::NotStarted(app.clone(), why)
    }
}
