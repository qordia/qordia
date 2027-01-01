//! Answers the agent owes until a later input settles them: an `open` waits for the instance
//! it launched to connect and, with a context, to listen for it; a raised intent waits for its
//! handler to listen for it.

use core::time::Duration;
use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use qordia_core::{AppId, InstanceId, Limit, Timestamp};
use qordia_types::fdc3::{
    AgentResponse, AppIdentifier, AppRequestMeta, Context, IntentResolution, OpenError,
    OpenErrorResponsePayload, OpenSuccessResponsePayload, ResolveError,
};

use crate::agent::Agent;
use crate::delivery::Delivery;
use crate::raise::{Answer, Raised};
use crate::turn::Turn;

/// How long an instance has to connect, and to listen for what it was opened or raised with.
/// Shorter than the proxy's wait for a launch, so the app sees the agent's error.
const DELIVERY_TIMEOUT: Duration = Duration::from_secs(30);

/// The instance owed an answer, and the request it answers.
#[derive(Debug)]
pub(crate) struct Asker {
    pub(crate) from: InstanceId,
    pub(crate) request: AppRequestMeta,
    /// Whether its page has gone, closed or reloaded, so that nothing answers it.
    pub(crate) gone: bool,
}

/// What waits on an instance.
#[derive(Debug)]
pub(crate) enum Awaits {
    /// An `open`, with the context it opened the app with.
    Open(Option<Delivery>),
    /// A raised intent, for the instance to handle.
    Intent(Raised),
}

/// An answer waiting on an instance.
#[derive(Debug)]
pub(crate) struct Waiting {
    started: Timestamp,
    asker: Asker,
    /// The instance, and its app.
    instance: InstanceId,
    app: AppId,
    awaits: Awaits,
}

impl Waiting {
    /// What its instance is to get, if it is opened with anything.
    const fn delivery(&self) -> Option<&Delivery> {
        match &self.awaits {
            Awaits::Open(delivery) => delivery.as_ref(),
            Awaits::Intent(raised) => Some(&raised.delivery),
        }
    }

    /// How FDC3 addresses its instance.
    fn identifier(&self) -> AppIdentifier {
        AppIdentifier {
            app_id: self.app.to_string(),
            instance_id: Some(self.instance.to_string()),
            desktop_agent: None,
        }
    }
}

impl Agent {
    /// The answers that wait for an app to join or to listen, which [`Limit::PendingDeliveries`]
    /// caps.
    #[must_use]
    pub fn deliveries_waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Whether another answer can wait, on a new instance when `launching`.
    pub(crate) fn room_to_wait(&self, launching: bool) -> bool {
        let pending = Limit::PendingDeliveries
            .check(self.waiting.len() + 1)
            .is_ok();
        let room = || Limit::Instances.check(self.instances_held() + 1).is_ok();
        pending && (!launching || room())
    }

    /// Has `asker` wait on `instance`, of `app`, for `awaits`.
    pub(crate) fn wait(
        &mut self,
        turn: &Turn<'_>,
        asker: Asker,
        instance: InstanceId,
        app: AppId,
        awaits: Awaits,
    ) {
        self.waiting.push(Waiting {
            started: turn.now(),
            asker,
            instance,
            app,
            awaits,
        });
    }

    /// Answers what is ready and fails what is overdue. Runs after every input, once the
    /// input's own response has gone.
    pub(crate) fn settle(&mut self, turn: &mut Turn<'_>) {
        for waiting in mem::take(&mut self.waiting) {
            if self.is_ready(&waiting) {
                self.deliver(turn, waiting);
            } else if turn.now().saturating_since(waiting.started) >= DELIVERY_TIMEOUT {
                self.fail(turn, waiting, true);
            } else {
                self.waiting.push(waiting);
            }
        }
    }

    /// Fails what waits on `instance`, which closed or could not be launched. A reload is not
    /// a close, so what waits on a reloading instance keeps waiting.
    pub(crate) fn abandon(&mut self, turn: &mut Turn<'_>, instance: &InstanceId) {
        for waiting in self.take_waiting(instance) {
            self.fail(turn, waiting, false);
        }
    }

    /// Takes out what waits on `instance`.
    fn take_waiting(&mut self, instance: &InstanceId) -> Vec<Waiting> {
        let on_it = |waiting: &mut Waiting| waiting.instance == *instance;
        self.waiting.extract_if(.., on_it).collect()
    }

    /// What has waited longest on `instance`.
    fn waiting_on(&self, instance: &InstanceId) -> Option<&Waiting> {
        let mut waiting = self.waiting.iter();
        waiting.find(|waiting| waiting.instance == *instance)
    }

    /// The instance of `app` that is being launched, if one is.
    pub(crate) fn launching(&self, app: &AppId) -> Option<&InstanceId> {
        let mut waiting = self.waiting.iter();
        let found = waiting.find(|waiting| waiting.app == *app);
        found.map(|waiting| &waiting.instance)
    }

    /// The context that `instance`, which the agent launched, is to get first. `None` once it has it, or
    /// when it was opened with none.
    #[must_use]
    pub fn launched_with(&self, instance: &InstanceId) -> Option<&Context> {
        Some(&self.waiting_on(instance)?.delivery()?.context)
    }

    /// Settles what waits on `instance`, which has what it was launched with and never connects.
    pub(crate) fn handed(&mut self, turn: &mut Turn<'_>, instance: &InstanceId) {
        for waiting in self.take_waiting(instance) {
            self.settle_handed(turn, waiting);
        }
    }

    /// Answers `waiting`, whose instance has what it was launched with. The result of an intent is
    /// empty, as nothing can come back.
    fn settle_handed(&mut self, turn: &mut Turn<'_>, waiting: Waiting) {
        let source = waiting.identifier();
        let asker = waiting.asker;
        match waiting.awaits {
            Awaits::Open(delivery) => {
                if let Some(delivery) = delivery {
                    turn.handed(&waiting.instance, delivery.opened(turn));
                }
                if !asker.gone {
                    self.answer_open(turn, &asker.from, &asker.request, Ok(source));
                }
            }
            Awaits::Intent(raised) => {
                let (kind, intent) = (raised.kind, raised.intent.clone());
                turn.handed(&waiting.instance, raised.event(turn.event_meta(), &asker));
                let handler = source.clone();
                let went = Answer::Resolved(IntentResolution { intent, source });
                self.answer_raise(turn, &asker, kind, Ok(went));
                self.pay_nothing(turn, &asker, handler);
            }
        }
    }

    /// Marks what `instance` asked for as unanswered, now that its page is gone, so a page
    /// that reloads is never answered for the one before it. What it asked for still happens.
    pub(crate) fn forget_asks(&mut self, instance: &InstanceId) {
        let asked = self.waiting.iter_mut();
        for waiting in asked.filter(|waiting| waiting.asker.from == *instance) {
            waiting.asker.gone = true;
        }
    }

    /// The app an instance id belongs to: that of the instance connected under it, or of the
    /// one being launched under it.
    pub(crate) fn app_of(&self, instance: &InstanceId) -> Option<&str> {
        if let Some(connection) = self.connections.get(instance) {
            return Some(&connection.metadata.app_id);
        }
        self.waiting_on(instance)
            .map(|waiting| waiting.app.as_str())
    }

    /// The instances [`Limit::Instances`] counts: those connected, and those launched that have
    /// not connected yet.
    pub(crate) fn instances_held(&self) -> usize {
        let waiting = self.waiting.iter().map(|waiting| &waiting.instance);
        let starting = waiting.filter(|instance| !self.connections.contains_key(*instance));
        // Several may wait on one.
        self.connections.len() + starting.collect::<BTreeSet<_>>().len()
    }

    /// Whether the instance that `waiting` is for is ready.
    fn is_ready(&self, waiting: &Waiting) -> bool {
        let Some(connection) = self.connections.get(&waiting.instance) else {
            return false;
        };
        match &waiting.awaits {
            Awaits::Open(delivery) => {
                let delivery = delivery.as_ref();
                delivery.is_none_or(|d| connection.listens_anywhere(&d.context_type))
            }
            Awaits::Intent(raised) => raised.heard_by(connection),
        }
    }

    fn deliver(&mut self, turn: &mut Turn<'_>, waiting: Waiting) {
        let opened = waiting.identifier();
        let asker = waiting.asker;
        let delivery = match waiting.awaits {
            Awaits::Intent(raised) => {
                return self.hand_over(turn, &asker, &waiting.instance, raised);
            }
            Awaits::Open(delivery) => delivery,
        };
        if !asker.gone {
            self.answer_open(turn, &asker.from, &asker.request, Ok(opened));
        }
        let Some(delivery) = delivery else {
            return;
        };
        let event = delivery.opened(turn);
        turn.send_event(&waiting.instance, &Arc::new(event));
    }

    /// Fails what waited: it `timed_out`, or its instance closed or could not start.
    fn fail(&self, turn: &mut Turn<'_>, waiting: Waiting, timed_out: bool) {
        let asker = &waiting.asker;
        if asker.gone {
            return;
        }
        match waiting.awaits {
            Awaits::Open(_) => {
                let connected = self.connections.contains_key(&waiting.instance);
                let error = match (timed_out, connected) {
                    (false, _) => OpenError::ErrorOnLaunch,
                    (true, false) => OpenError::ApiTimeout,
                    (true, true) => OpenError::AppTimeout,
                };
                self.answer_open(turn, &asker.from, &asker.request, Err(error));
            }
            Awaits::Intent(raised) => {
                let failed = Err(ResolveError::IntentDeliveryFailed);
                self.answer_raise(turn, asker, raised.kind, failed);
            }
        }
    }

    /// Sends `from` the answer to its `open`.
    pub(crate) fn answer_open(
        &self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: &AppRequestMeta,
        result: Result<AppIdentifier, OpenError>,
    ) {
        let payload = match result {
            Ok(app_identifier) => OpenSuccessResponsePayload { app_identifier }.into(),
            Err(error) => OpenErrorResponsePayload {
                error: error.into(),
            }
            .into(),
        };
        let response = |meta| AgentResponse::OpenResponse { meta, payload };
        self.answer_later(turn, from, request, response);
    }
}
