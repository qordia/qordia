//! Pages that failed. One whose process ended loads again by itself, as often as [`Retries`]
//! allows, in the window it was in, which is made again if its browser process ended. Until then
//! it is as good as closed for the desktop agent. The user decides about an app that hangs. An app
//! that fails too often gives way to a page that says so, and a module stays down (ADR 0017).

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_audit::Event as Audited;
use qordia_core::{InstanceId, Retries, Timestamp, lock};
use qordia_manifest::App;
use qordia_modules::Loaded;
use qordia_permissions::Principal;
use qordia_windows::{HostEvent, PageFailure, Question, Spot, StoppedText, own_place};

use super::Runtime;
use super::opening::Start;
use super::protecting::audited_as;
use super::slots::slot_of;
use super::texts::OwnText;
use crate::error::RuntimeError;

/// How long the user is not asked again about a page they chose to wait for.
const PATIENCE: Duration = Duration::from_mins(1);

/// What follows for a page that failed, the gentlest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Again {
    /// It loads again in its window.
    Load,
    /// Its window is made again.
    Rebuild,
    /// It failed too often. An app's window is made again, on a page that says so; a module's closes.
    Stop,
}

/// Whether the user is asked about a page that hangs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Asked {
    #[default]
    No,
    /// They have not answered yet.
    Now,
    /// They chose to wait then.
    Waits(Timestamp),
}

/// What is under way for one page.
#[derive(Debug, Default)]
struct Recovery {
    retries: Retries,
    /// What follows, and when, if anything does.
    due: Option<(Timestamp, Again)>,
    /// Whether the host is making its window again, which it does once at a time.
    rebuilding: bool,
    /// The tries of the page that says the app stopped, while its window shows that.
    stopped: Option<Retries>,
    asked: Asked,
}

/// The pages that failed, while their windows are there, and the runtime's sign-in page.
#[derive(Debug, Default)]
pub(super) struct Recovering {
    pages: BTreeMap<InstanceId, Recovery>,
    sign_in: Retries,
    /// When the sign-in page opens again, if it is to.
    sign_in_due: Option<Timestamp>,
}

impl Recovery {
    /// Plans that a page that failed at `now` comes back as `again` says, unless it fails too often.
    fn plan(&mut self, now: Timestamp, again: Again) {
        // The host may report one failure twice, such as the end of both processes.
        if let Some((_, planned)) = &mut self.due {
            *planned = again.max(*planned);
            return;
        }
        let (retries, again) = match &mut self.stopped {
            Some(own) => (own, Again::Stop),
            None => (&mut self.retries, again),
        };
        if let Some(wait) = retries.after_failure(now) {
            self.due = Some((now.saturating_add(wait), again));
        } else if self.stopped.is_none() {
            self.due = Some((now, Again::Stop));
        }
    }

    fn is_due(&self, now: Timestamp) -> bool {
        !self.rebuilding && self.due.is_some_and(|(at, _)| at <= now)
    }
}

impl Runtime {
    /// What the host reports about the page of a window, if `event` is about one.
    pub(super) fn on_page_event(&self, event: &HostEvent) {
        match event {
            HostEvent::PageFailed { instance, how } => self.page_failed(instance, *how),
            HostEvent::Answered { instance, yes } => self.answered(instance, *yes),
            HostEvent::Rebuilt(instance) => {
                self.rebuilt(instance);
                self.dress_new(instance);
            }
            HostEvent::Closed(instance) | HostEvent::OpenFailed { instance, .. } => {
                lock(&self.recovering).pages.remove(instance);
            }
            _ => {}
        }
    }

    fn page_failed(&self, instance: &InstanceId, how: PageFailure) {
        // Its window may have closed since.
        let Ok(who) = self.owner_of(instance) else {
            return;
        };
        let whose = audited_as(who, instance);
        let reason = match how {
            PageFailure::Ended => "the process that ran it ended",
            PageFailure::Hung => "it does not answer the user",
            PageFailure::BrowserEnded => "the browser process of the desk ended",
        };
        tracing::warn!(id = whose.id(), %instance, reason, "a page failed");
        self.ports
            .audit
            .record(&Audited::PageFailed { whose, reason });
        self.record(Some(instance), "page.failed", reason);
        let again = match (how, who) {
            (PageFailure::Hung, Principal::App(app)) => {
                if self.viewer().is_ok() {
                    self.ask_about(instance, &app.title);
                }
                return;
            }
            (PageFailure::Ended, _) => Again::Load,
            // A page that hangs does not let another load in its place.
            (PageFailure::Hung | PageFailure::BrowserEnded, _) => Again::Rebuild,
        };
        self.fdc3_lost(instance);
        let now = self.ports.clock.now();
        let mut recovering = lock(&self.recovering);
        let recovery = recovering.pages.entry(instance.clone()).or_default();
        // A question about the page that is gone no longer counts.
        recovery.asked = Asked::No;
        recovery.plan(now, again);
    }

    /// The app's or module's own page starts to load in the window of `instance`, which no longer
    /// says that the app stopped, if it did.
    pub fn page_starts(&self, instance: &InstanceId) {
        if let Some(recovery) = lock(&self.recovering).pages.get_mut(instance) {
            recovery.stopped = None;
        }
    }

    /// Asks the user whether to wait for the app titled `title` in the window of `instance`.
    fn ask_about(&self, instance: &InstanceId, title: &str) {
        let now = self.ports.clock.now();
        let mut recovering = lock(&self.recovering);
        let recovery = recovering.pages.entry(instance.clone()).or_default();
        let ask = match recovery.asked {
            Asked::No => true,
            Asked::Now => false,
            Asked::Waits(since) => now.saturating_since(since) >= PATIENCE,
        };
        if !ask || recovery.due.is_some() {
            return;
        }
        recovery.asked = Asked::Now;
        drop(recovering);
        let texts = self.texts();
        let question = Question {
            title: texts.own(OwnText::Hung, &[("app", title)]),
            text: texts.own(OwnText::HungWhy, &[]),
            yes: texts.own(OwnText::Reload, &[]),
            no: texts.own(OwnText::Wait, &[]),
        };
        if let Err(error) = self.ports.host.ask(instance, question) {
            tracing::warn!(%instance, %error, "cannot ask about an app that hangs");
            if let Some(recovery) = lock(&self.recovering).pages.get_mut(instance) {
                recovery.asked = Asked::No;
            }
        }
    }

    /// The user wants the app of `instance`, which hung, loaded again, or not.
    fn answered(&self, instance: &InstanceId, reload: bool) {
        let now = self.ports.clock.now();
        let mut recovering = lock(&self.recovering);
        // Its window may have closed since, or its page gone.
        let asked = recovering.pages.get_mut(instance);
        let Some(recovery) = asked.filter(|page| page.asked == Asked::Now) else {
            return;
        };
        recovery.asked = if reload { Asked::No } else { Asked::Waits(now) };
        if !reload {
            return;
        }
        // As the user asked, it uses up no try.
        recovery.due = Some((now, Again::Rebuild));
        drop(recovering);
        self.fdc3_lost(instance);
    }

    /// The host made the window of `instance` again. One the desk shows for a slot shows again.
    fn rebuilt(&self, instance: &InstanceId) {
        if let Some(recovery) = lock(&self.recovering).pages.get_mut(instance) {
            recovery.rebuilding = false;
        }
        let for_slot = slot_of(&self.module_windows().slots, instance).is_some();
        if for_slot {
            self.raise_slot(instance);
        } else {
            self.check_empty_again(instance);
        }
    }

    /// Lets time pass for the pages that are to come back. Those of windows still opening wait for
    /// them, and those that only start while someone may use the desk, for that.
    pub(super) fn recover_tick(&self) {
        let now = self.ports.clock.now();
        let mut recovering = lock(&self.recovering);
        let sign_in = recovering.sign_in_due.take_if(|at| *at <= now).is_some();
        let due = recovering.pages.iter().filter(|(_, page)| page.is_due(now));
        let due: Vec<InstanceId> = due.map(|(instance, _)| instance.clone()).collect();
        drop(recovering);
        if sign_in && self.user().is_err() {
            self.ports.host.raise_sign_in();
        }
        for instance in due.iter().filter(|instance| self.may_come_back(instance)) {
            let mut recovering = lock(&self.recovering);
            let Some(page) = recovering.pages.get_mut(instance) else {
                continue;
            };
            let Some((_, again)) = page.due.take() else {
                continue;
            };
            page.rebuilding = again != Again::Load;
            if again == Again::Stop {
                page.stopped.get_or_insert_default();
            }
            drop(recovering);
            if let Err(error) = self.bring_back(instance, again) {
                tracing::warn!(%instance, %error, "cannot load a page that failed again");
                self.rebuilt(instance);
            }
        }
    }

    fn may_come_back(&self, instance: &InstanceId) -> bool {
        let windows = self.module_windows();
        let of_module = windows.registry.window(instance).is_ok();
        let for_slot = slot_of(&windows.slots, instance).is_some();
        drop(windows);
        let opened = of_module || self.registry().window(instance).is_ok();
        opened && !self.is_leaving() && (for_slot || self.user().is_ok())
    }

    fn bring_back(&self, instance: &InstanceId, again: Again) -> Result<(), RuntimeError> {
        tracing::info!(%instance, ?again, "bringing back a page that failed");
        match (self.owner_of(instance)?, again) {
            (Principal::Module(loaded), Again::Stop) => {
                self.give_module_up(instance, loaded);
                Ok(())
            }
            (Principal::Module(_), Again::Load) => self.load_module_again(instance),
            (Principal::Module(loaded), Again::Rebuild) => {
                self.hide_module(instance)?;
                let spec = self.module_spec(loaded, instance.clone());
                Ok(self.ports.host.rebuild(spec, None)?)
            }
            (Principal::App(_), Again::Load) => Ok(self.ports.host.reload(instance)?),
            (Principal::App(app), _) => self.rebuild_app(instance, app, again),
        }
    }

    /// Has the host make the window `instance` of `app` again where it is: on the app's page, or if
    /// it is to [`Again::Stop`], on one that says so.
    fn rebuild_app(
        &self,
        instance: &InstanceId,
        app: &App,
        again: Again,
    ) -> Result<(), RuntimeError> {
        let window = self.registry().window(instance)?;
        let monitors = self.monitors_now();
        let place = own_place(&window, &monitors);
        let (corner, size) = place.map_or(window.own, |(_, corner, size)| (corner, size));
        let route = lock(&self.owned)
            .get(instance)
            .and_then(|owned| owned.route.clone());
        let start = Start {
            route,
            spot: Some(Spot::Corner(corner)),
            size: Some(size),
            maximised: window.state.maximised,
            ..Start::default()
        };
        let spec = self.app_spec(app, instance, &start)?;
        let stopped = (again == Again::Stop).then(|| {
            let texts = self.texts();
            StoppedText {
                lang: self.own_lang(&texts),
                title: texts.own(OwnText::Stopped, &[("app", &app.title)]),
                why: texts.own(OwnText::StoppedWhy, &[]),
                again: texts.own(OwnText::LoadAgain, &[]),
            }
        });
        Ok(self.ports.host.rebuild(spec, stopped)?)
    }

    /// Closes the window `instance` of the module `loaded`, whose page failed too often, and tells
    /// the user.
    fn give_module_up(&self, instance: &InstanceId, loaded: &Loaded) {
        self.module_windows().registry.close(instance);
        self.close_windows(core::slice::from_ref(instance));
        let texts = self.texts();
        let title = texts.module_title(loaded);
        let title = texts.own(OwnText::Stopped, &[("app", &title)]);
        let body = texts.own(OwnText::ModuleStopped, &[]);
        self.ports.notifier.notify(&title, &body);
    }

    /// The page of a strip of tabs failed, whose `retries` the host keeps. Answers how long until the host loads
    /// it again, unless it failed as often as any page may.
    pub fn strip_failed(&self, retries: &mut Retries) -> Option<Duration> {
        retries.after_failure(self.ports.clock.now())
    }

    /// The runtime's sign-in page failed, so the host closed it. It opens again, as often as any
    /// page may, while nobody is signed in.
    pub fn sign_in_page_failed(&self) {
        if self.is_leaving() || self.user().is_ok() {
            return;
        }
        let now = self.ports.clock.now();
        let mut recovering = lock(&self.recovering);
        if recovering.sign_in_due.is_none() {
            let wait = recovering.sign_in.after_failure(now);
            recovering.sign_in_due = wait.map(|wait| now.saturating_add(wait));
        }
    }
}
