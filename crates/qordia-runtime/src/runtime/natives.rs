//! Native apps: programs on this computer that the user starts from the desk, or that the desktop
//! agent launches. The processes port starts them, and tells by its news what became of each. One that
//! speaks FDC3 joins the desk over the bridge, and another may start with a context in its arguments. The
//! desk never starts one again by itself, and ends only those that the manifest says close with it: once
//! the user quits or signs out, their windows are asked to close, and what still runs after
//! [`CLOSE_WAIT`] is ended.

mod starting;

use core::mem;
use core::time::Duration;
use std::collections::BTreeMap;

use qordia_audit::{Event as Audited, Failure};
use qordia_core::{AppId, InstanceId, Limit, Timestamp, lock};
use qordia_fdc3::Input;
use qordia_manifest::{App, AppSource, Native};
use qordia_types::windows_v1::StartedApp;
use qordia_workspace::UserKey;

use super::Runtime;
use super::answers::{Answer, DeskApp};
use crate::error::RuntimeError;
use crate::processes::{Became, News, NotStarted, Processes};

/// How long an app that closes with the desk has to, from when the desk is over.
const CLOSE_WAIT: Duration = Duration::from_secs(10);
/// How long the desk waits for it in all, before it ends without it.
const GONE_WAIT: Duration = Duration::from_secs(12);

/// A native app that runs, or is about to.
struct Running {
    app: AppId,
    /// Who started it.
    user: UserKey,
    /// Whether it closes with the desk.
    closes: bool,
    /// Whether the context that the desktop agent launched it with is in its arguments. The agent hears
    /// that it has that once it runs.
    handed: bool,
    /// Where its program is, once it runs.
    path: Option<String>,
    /// Since when it is to close, once the desk is over for its user.
    closing: Option<Timestamp>,
    /// Whether its user has left, and the desktop agent knows that it is not for the next one.
    left: bool,
}

/// The native apps. Held across the calls to the processes port, which neither block nor call back. The
/// calls that wait may be taken while they are held, but never the other way round.
#[derive(Default)]
pub(super) struct Natives {
    running: BTreeMap<InstanceId, Running>,
    /// The apps whose program cannot start on this computer, as last found.
    unavailable: BTreeMap<AppId, Unavailable>,
}

/// That a program cannot start.
struct Unavailable {
    why: String,
    /// Whether the desk is looking again.
    checking: bool,
}

impl Running {
    /// `native`, the app `app`, which `user` starts.
    const fn of(app: AppId, user: UserKey, native: &Native) -> Self {
        Self {
            app,
            user,
            closes: native.closes_with_desk,
            handed: false,
            path: None,
            closing: None,
            left: false,
        }
    }
}

impl Natives {
    /// The instance that `native`, the app `app`, runs as for `user`, if the desk runs one at a time. One
    /// that closes as whoever started it left is not for the next user.
    fn running_one(
        &self,
        processes: &dyn Processes,
        app: &AppId,
        native: &Native,
        user: &UserKey,
    ) -> Option<(&InstanceId, &Running)> {
        if !native.one {
            return None;
        }
        let serves = |it: &Running| it.app == *app && (!it.closes || it.user == *user);
        let mut running = self.running.iter();
        running.find(|(instance, it)| serves(it) && processes.runs(instance))
    }

    /// Has `processes` start `native` as `instance`, which is `starting`.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Core`] when as many run as may.
    fn begin(
        &mut self,
        processes: &dyn Processes,
        instance: InstanceId,
        native: &Native,
        starting: Running,
    ) -> Result<(), RuntimeError> {
        Limit::NativeApps.check(self.running.len() + 1)?;
        processes.begin(&instance, &starting.app, native);
        self.running.insert(instance, starting);
        Ok(())
    }

    /// The program of `app` cannot start as `why` says, or can.
    fn found(&mut self, app: AppId, why: Option<String>) {
        match why {
            Some(why) => {
                let checking = false;
                self.unavailable.insert(app, Unavailable { why, checking })
            }
            None => self.unavailable.remove(&app),
        };
    }
}

impl Runtime {
    /// Has the processes port find out which native apps of the desk can start, for the pages that list
    /// them. A headless desk starts none.
    pub(super) fn check_natives(&self) {
        let processes = self.ports.processes.as_deref();
        let Some(processes) = processes.filter(|_| !self.kind.headless) else {
            return;
        };
        for app in self.manifest.apps() {
            if let AppSource::Native(native) = &app.source {
                processes.check(&app.id, native);
            }
        }
    }

    /// The apps that a call can open for the user, each with whether it can start here if it is native.
    pub(super) fn desk_apps(&self) -> Vec<DeskApp> {
        let natives = lock(&self.natives);
        let listed = self.launchable().map(|app| {
            let native = app.source.is_native();
            let unavailable = match self.processes() {
                Err(error) if native => Some(error.to_string()),
                _ => natives.unavailable.get(&app.id).map(|it| it.why.clone()),
            };
            DeskApp::of(app, unavailable)
        });
        listed.collect()
    }

    /// Whether `instance` is of a native app, whose windows the desk does not have.
    pub(super) fn is_native(&self, instance: &InstanceId) -> bool {
        lock(&self.natives).running.contains_key(instance)
    }

    /// Whether the desk found that the program of `app` cannot start on this computer. It then looks again,
    /// for whoever asks next, as the program may have been installed or mended since.
    pub(super) fn cannot_start(&self, app: &App) -> bool {
        let AppSource::Native(native) = &app.source else {
            return false;
        };
        let mut natives = lock(&self.natives);
        let Some(unavailable) = natives.unavailable.get_mut(&app.id) else {
            return false;
        };
        let checks = mem::replace(&mut unavailable.checking, true);
        if let Some(processes) = self.ports.processes.as_ref().filter(|_| !checks) {
            processes.check(&app.id, native);
        }
        true
    }

    /// The app that `instance` runs as, if it is of a native app.
    pub(super) fn native_app_of(&self, instance: &InstanceId) -> Option<AppId> {
        let natives = lock(&self.natives);
        natives.running.get(instance).map(|it| it.app.clone())
    }

    /// Checks that the desk started `instance` of the native app `app` for `user`, and that it runs still.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::NotRunning`], and [`RuntimeError::AnotherUser`].
    pub(super) fn runs_for(
        &self,
        instance: &InstanceId,
        app: &AppId,
        user: &UserKey,
    ) -> Result<(), RuntimeError> {
        let processes = self.processes()?;
        let natives = lock(&self.natives);
        let running = natives.running.get(instance);
        match running.filter(|_| processes.runs(instance)) {
            Some(running) if running.user == *user => Ok(()),
            Some(_) => Err(RuntimeError::AnotherUser(app.clone())),
            None => Err(RuntimeError::NotRunning(app.clone())),
        }
    }

    /// Lets time pass for the programs of extensions and of native apps: takes in what became of each.
    pub(super) fn processes_tick(&self) {
        let Some(processes) = self.ports.processes.as_deref() else {
            return;
        };
        let mut ended = Vec::new();
        for news in processes.news() {
            match news {
                News::Extension(it) => ended.push(it),
                News::Checked(app, why) => lock(&self.natives).found(app, why),
                News::Native(instance, became) => self.native_became(&instance, became),
            }
        }
        self.extensions_tick(processes, ended);
        self.close_natives(processes);
    }

    /// Whether the desk, which is about to end, waits for a native app that closes with it.
    pub(super) fn waits_for_natives(&self) -> bool {
        let now = self.ports.clock.now();
        let natives = lock(&self.natives);
        let mut closing = natives.running.values().filter(|it| it.closes);
        closing.any(|it| {
            it.closing
                .is_none_or(|since| now.saturating_since(since) < GONE_WAIT)
        })
    }

    /// The port that starts native apps.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::NoNatives`] where there is none, as in a test of a desk.
    fn processes(&self) -> Result<&dyn Processes, RuntimeError> {
        let processes = self.ports.processes.as_deref();
        processes.ok_or(RuntimeError::NoNatives)
    }

    fn started(&self, app: &AppId, instance: &InstanceId) -> Result<Answer, RuntimeError> {
        Ok(Answer::Started(StartedApp {
            instance_id: instance.to_string(),
            app_id: app.to_string(),
            title: self.any_app(app)?.title.clone(),
            native: true,
        }))
    }

    /// Takes in what `instance` of a native app `became`: records it, tells the desktop agent, and answers
    /// the calls that waited.
    fn native_became(&self, instance: &InstanceId, became: Became) {
        let mut natives = lock(&self.natives);
        let Some(running) = natives.running.get_mut(instance) else {
            return;
        };
        let app = running.app.clone();
        let answer = match became {
            Became::Started(path) => {
                running.path = Some(path.clone());
                let handed = running.handed;
                natives.found(app.clone(), None);
                drop(natives);
                let audited = Audited::AppLaunched(&app, instance, Some(&path));
                self.ports.audit.record(&audited);
                if handed {
                    self.report(Input::Handed { instance });
                }
                self.started(&app, instance)
            }
            Became::Refused(why) => {
                natives.running.remove(instance);
                natives.found(app.clone(), Some(why.reason.clone()));
                drop(natives);
                let (path, reason) = (&why.path, &why.reason);
                tracing::warn!(%app, path, reason, "a native app did not start");
                self.native_refused(&app, &why);
                self.fdc3_gone(instance);
                Err(RuntimeError::NotStarted(app, why))
            }
            Became::Ended => {
                let ran = natives.running.remove(instance);
                drop(natives);
                if let Some(path) = ran.and_then(|it| it.path) {
                    let audited = Audited::AppClosed(&app, instance, Some(&path));
                    self.ports.audit.record(&audited);
                }
                self.program_ended(instance, app);
                Err(RuntimeError::NeverOpened)
            }
        };
        self.resume(|call| call.instance == *instance, &answer);
    }

    /// Records that the program of `app` did not start.
    fn native_refused(&self, app: &AppId, why: &NotStarted) {
        let NotStarted { code, reason, path } = why;
        let why = Failure {
            code: *code,
            reason,
        };
        self.ports
            .audit
            .record(&Audited::AppRejected(app, path, why));
    }

    /// Has the apps that close with the desk do so, once it is over for whoever started them. Once their user
    /// has left, the desktop agent has them no more, unless that user is back and they join again.
    fn close_natives(&self, processes: &dyn Processes) {
        let (now, owner) = (self.ports.clock.now(), self.owner());
        let is_leaving = self.is_leaving();
        let mut left = Vec::new();
        let mut natives = lock(&self.natives);
        for (instance, running) in natives.running.iter_mut().filter(|(_, it)| it.closes) {
            let has_left = owner.as_ref() != Some(&running.user);
            if has_left && !running.left {
                left.push(instance.clone());
            }
            running.left = has_left;
            if !is_leaving && !has_left {
                running.closing = None;
                continue;
            }
            let anew = running.closing.is_none();
            let since = *running.closing.get_or_insert(now);
            if now.saturating_since(since) >= CLOSE_WAIT {
                processes.end(instance);
            } else {
                processes.ask_to_close(instance, anew);
            }
        }
        drop(natives);
        for instance in left {
            self.fdc3_lost(&instance);
        }
    }
}
