//! Notifications. Apps and modules create them, and the first module granted
//! `notifications.manage`, the notification center, shows them once its page listens. Until then
//! each waits for it a while. The operating system shows, a few at a time, those that wait too
//! long, those that find the queue full, and all of them while the center's module is down.

use core::time::Duration;
use std::collections::VecDeque;
use std::sync::MutexGuard;

use qordia_audit::{Event as Audited, RuntimeFailure};
use qordia_core::{InstanceId, Limit, Timestamp, json_length, lock};
use qordia_permissions::{Command, Principal};
use qordia_types::NotificationRequest;
use qordia_types::notification_created_v1::{
    Notification, NotificationButton, NotificationCreated, NotificationCreatedType,
};
use serde::Deserialize;
use serde_json::Value;

use super::answers::Answer;
use super::calls::read;
use super::modules::known_as;
use super::texts::{OwnText, Texts};
use super::{LISTEN_WAIT, Runtime};
use crate::error::RuntimeError;
use crate::events::Event;

/// How long a notification the operating system showed counts against
/// [`Limit::SystemNotifications`].
const SYSTEM_WINDOW: Duration = Duration::from_secs(10);
/// The most characters of a title, and of a body, the operating system is given: more than it
/// shows, and within what it takes.
const SYSTEM_CHARS: (usize, usize) = (128, 1024);

/// The notification center's page, once it listens, the notifications waiting for one, and when
/// the operating system showed its last few.
#[derive(Default)]
pub(super) struct Notifying {
    /// The number of the last notification created.
    created: u64,
    listener: Option<InstanceId>,
    /// Oldest first, each with when it was created.
    waiting: VecDeque<(Timestamp, Notification)>,
    /// Oldest first.
    shown: VecDeque<Timestamp>,
}

impl Notifying {
    /// How many notifications wait for the center.
    pub(super) fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Has `notification`, made at `now`, wait for the center. Gives back the oldest waiting
    /// when there is no room for it.
    fn wait(&mut self, now: Timestamp, notification: Notification) -> Option<Notification> {
        let full = self.waiting.len() >= Limit::PendingNotifications.max();
        let oldest = full.then(|| self.waiting.pop_front()).flatten();
        self.waiting.push_back((now, notification));
        oldest.map(|(_, oldest)| oldest)
    }

    /// Whether the operating system may show one more notification at `now`, and if so counts it.
    fn system_room(&mut self, now: Timestamp) -> bool {
        let past = self
            .shown
            .partition_point(|at| now.saturating_since(*at) >= SYSTEM_WINDOW);
        self.shown.drain(..past);
        let room = self.shown.len() < Limit::SystemNotifications.max();
        if room {
            self.shown.push_back(now);
        }
        room
    }
}

/// The argument of `create_notification`.
#[derive(Deserialize)]
struct New {
    notification: NotificationRequest,
}

/// The argument of `listen_notifications`.
#[derive(Deserialize)]
struct Listens {
    listening: bool,
}

/// The argument of `show_on_system`: the notification to show, in the shape the center is given.
#[derive(Deserialize)]
struct Created {
    created: Notification,
}

impl Runtime {
    /// The calls about notifications: creating one, and hearing of them as the desk's
    /// notification center.
    pub(super) fn run_notifications(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: &Value,
    ) -> Result<Answer, RuntimeError> {
        match (command, who) {
            (Command::CreateNotification, _) => {
                let New { notification } = read(args)?;
                let id = self.notify(who, notification)?;
                return Ok(Answer::Notification(id));
            }
            (Command::ShowOnSystem, Principal::Module(_)) => {
                let shown = self.show_created(&read::<Created>(args)?.created)?;
                return Ok(Answer::Whether(shown));
            }
            (Command::ListenNotifications, Principal::Module(_)) => {
                let Listens { listening } = read(args)?;
                self.listen_notifications(me, listening);
            }
            (other, _) => return Err(RuntimeError::NotAnApp(other)),
        }
        Ok(Answer::Passed)
    }

    /// `create_notification`: `who` shows the user `request`. Answers its id.
    ///
    /// # Errors
    ///
    /// [`RuntimeError`] when it has too many buttons, is too large, or has a context with no type.
    pub(super) fn notify(
        &self,
        who: Principal<'_>,
        request: NotificationRequest,
    ) -> Result<String, RuntimeError> {
        Limit::NotificationButtons.check(request.actions.len())?;
        Limit::NotificationBytes.check(json_length(&request))?;
        let typed = request.context.get("type").is_some_and(Value::is_string);
        if !(request.context.is_empty() || typed) {
            let why = "a notification's context needs a `type`".to_owned();
            return Err(RuntimeError::BadCall(why));
        }
        let (center_up, texts) = (self.notification_center_up(), self.texts());
        let mut notifying = self.notifying();
        notifying.created = notifying.created.wrapping_add(1);
        let id = notifying.created.to_string();
        let notification = self.notification(id.clone(), who, request, &texts);
        match (center_up, notifying.listener.clone()) {
            (false, _) => {
                drop(notifying);
                self.show_on_system(&notification);
            }
            // Under the lock, so the center gets notifications in the order they were made.
            (true, Some(listener)) => self.show_on_center(notification, &listener),
            (true, None) => {
                let oldest = notifying.wait(self.ports.clock.now(), notification);
                drop(notifying);
                if let Some(oldest) = oldest {
                    self.show_on_system(&oldest);
                }
            }
        }
        Ok(id)
    }

    /// `listen_notifications`: the notification center's page `me` starts or stops showing the
    /// notifications. Once it starts, it is given every notification waiting; once it stops, or
    /// its page goes, they wait for the next to listen.
    pub(super) fn listen_notifications(&self, me: &InstanceId, listening: bool) {
        let mut notifying = self.notifying();
        if !listening {
            if notifying.listener.as_ref() == Some(me) {
                notifying.listener = None;
            }
            return;
        }
        notifying.listener = Some(me.clone());
        // Under the lock, so they come before any made from now on.
        for (_, notification) in notifying.waiting.drain(..) {
            self.show_on_center(notification, me);
        }
    }

    /// `show_on_system`: the notification center has the operating system show `notification`,
    /// under the sender it names. Answers whether it does.
    ///
    /// # Errors
    ///
    /// [`RuntimeError`] when it is larger than a notification may be.
    pub(super) fn show_created(&self, notification: &Notification) -> Result<bool, RuntimeError> {
        Limit::NotificationBytes.check(json_length(notification))?;
        Ok(self.show_on_system(notification))
    }

    /// The operating system shows the notifications that have waited [`LISTEN_WAIT`].
    pub(super) fn notifications_tick(&self) {
        let now = self.ports.clock.now();
        let mut notifying = self.notifying();
        let waiting = &notifying.waiting;
        let count =
            waiting.partition_point(|(since, _)| now.saturating_since(*since) >= LISTEN_WAIT);
        let late: Vec<(Timestamp, Notification)> = notifying.waiting.drain(..count).collect();
        drop(notifying);
        for (_, notification) in late {
            tracing::warn!("the notification center did not listen in time");
            self.show_on_system(&notification);
        }
    }

    /// Tells the user, through the operating system, that the desk opened from the copy kept of its
    /// manifest, as its server does not answer.
    pub fn opened_offline(&self) {
        self.say(OwnText::Offline, OwnText::OfflineWhy);
    }

    /// Records that the desk started again by itself, after the runtime failed as `after` says, and
    /// tells the user, through the operating system.
    pub fn restarted(&self, after: RuntimeFailure) {
        self.ports.audit.record(&Audited::RuntimeRestarted(after));
        self.say(OwnText::Restarted, OwnText::RestartedWhy);
    }

    fn say(&self, title: OwnText, body: OwnText) {
        let texts = self.texts();
        let (title, body) = (texts.own(title, &[]), texts.own(body, &[]));
        self.ports.notifier.notify(&title, &body);
    }

    /// Tells the user, through the operating system, why the desk does without the modules, or the
    /// theme, of `reasons`, in one notification, and keeps them for a developer to inspect.
    pub fn left_out(&self, reasons: &[String]) {
        reasons.clone_into(&mut lock(&self.left_out));
        let Some(first) = reasons.first() else {
            return;
        };
        let (title, body) = match reasons.len() {
            1 => ("Part of the desk was left out".to_owned(), first.clone()),
            count => (
                format!("{count} parts of the desk were left out"),
                format!("{first}\nThe log says why the others were."),
            ),
        };
        self.ports.notifier.notify(&title, &body);
    }

    /// The notification `id` that `request` from `who` makes: its buttons, and then those the
    /// desk's modules contribute for its context's type, titled in `texts`.
    fn notification(
        &self,
        id: String,
        who: Principal<'_>,
        request: NotificationRequest,
        texts: &Texts<'_>,
    ) -> Notification {
        let mut actions = request.actions;
        let kind = request.context.get("type").and_then(Value::as_str);
        if let Some(kind) = kind {
            let modules = &self.admitted().modules;
            let contributed = modules.notification_actions(kind);
            actions.extend(contributed.map(|(_, action)| NotificationButton {
                app: serde_json::Map::new(),
                context: serde_json::Map::new(),
                intent: action.intent.clone(),
                title: texts.title(&action.id, &action.title),
            }));
        }
        Notification {
            actions,
            app: known_as(who, texts),
            body: request.body,
            context: request.context,
            id,
            metadata: request.metadata,
            title: request.title.into(),
        }
    }

    fn show_on_center(&self, notification: Notification, center: &InstanceId) {
        let event = Event::NotificationCreated(NotificationCreated {
            notification,
            type_: NotificationCreatedType::NotificationCreated,
        });
        self.announce(&event, core::slice::from_ref(center));
    }

    /// Shows `notification` as the operating system's, under its sender's name and without its
    /// buttons, which only a notification center has. While nobody is signed in, as when the
    /// desk is locked, it shows only who sent one. Past [`Limit::SystemNotifications`] in ten
    /// seconds, it is only logged. Answers whether the system shows it.
    fn show_on_system(&self, notification: &Notification) -> bool {
        if !self.notifying().system_room(self.ports.clock.now()) {
            let id = &notification.id;
            tracing::warn!(id, "too many notifications for the system to show this one");
            return false;
        }
        let (sender, texts) = (&notification.app.title, self.texts());
        let (title, body) = if self.viewer().is_ok() {
            let title = &notification.title;
            let values = [("app", sender.as_str()), ("title", title.as_str())];
            let body = notification.body.clone().unwrap_or_default();
            (texts.own(OwnText::Notified, &values), body)
        } else {
            (sender.clone(), texts.own(OwnText::NewNotification, &[]))
        };
        let (title_chars, body_chars) = SYSTEM_CHARS;
        let title: String = title.chars().take(title_chars).collect();
        let body: String = body.chars().take(body_chars).collect();
        self.ports.notifier.notify(&title, &body);
        true
    }

    /// Whether the notification center's module is up: its window opens or is open.
    fn notification_center_up(&self) -> bool {
        let modules = &self.admitted().modules;
        let Some(center) = modules.notification_center() else {
            return false;
        };
        let windows = self.module_instances(|loaded| loaded.module.id == *center);
        !windows.is_empty()
    }

    fn notifying(&self) -> MutexGuard<'_, Notifying> {
        lock(&self.notifying)
    }
}
