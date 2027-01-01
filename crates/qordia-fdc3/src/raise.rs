//! Raising intents: `raiseIntent` and `raiseIntentForContext`, handing an intent to its
//! handler, and answering the instance that raised it.

use std::ops::ControlFlow::{self, Break, Continue};
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_types::fdc3::{
    AgentEvent, AgentEventMeta, AgentResponse, AppIdentifier, AppIntent, AppRequest, Context,
    IntentEventPayload, IntentResolution, RaiseIntentErrorResponsePayload,
    RaiseIntentForContextNeedsResolutionResponsePayload, RaiseIntentForContextResponsePayload,
    RaiseIntentNeedsResolutionResponsePayload, RaiseIntentResponsePayload,
    RaiseIntentSuccessResponsePayload, ResolveError,
};

use crate::agent::Agent;
use crate::connection::Connection;
use crate::delivery::{Delivery, context_type};
use crate::resolve::Resolution;
use crate::turn::Turn;
use crate::waiting::{Asker, Awaits};

/// Which call raised an intent, which decides how it is answered.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RaiseKind {
    Intent,
    ForContext,
}

/// An intent on its way to its handler.
#[derive(Debug)]
pub(crate) struct Raised {
    pub(crate) intent: String,
    pub(crate) delivery: Delivery,
    pub(crate) kind: RaiseKind,
}

impl Raised {
    /// Whether `connection` listens for it.
    pub(crate) fn heard_by(&self, connection: &Connection) -> bool {
        connection.listens_for_intent(&self.intent, Some(&self.delivery.context_type))
    }

    /// The event that gives it to its handler, as `asker` raised it.
    pub(crate) fn event(self, meta: AgentEventMeta, asker: &Asker) -> AgentEvent {
        let payload = IntentEventPayload {
            context: self.delivery.context,
            intent: self.intent,
            metadata: self.delivery.metadata,
            raise_intent_request_uuid: asker.request.request_uuid.0.clone(),
        };
        AgentEvent::IntentEvent { meta, payload }
    }
}

/// What decides where a raise goes.
#[derive(Clone, Copy)]
struct Raise<'a> {
    /// The intent, or `None` for any the manifest declares for the context.
    intent: Option<&'a str>,
    context: &'a Context,
    target: Option<&'a AppIdentifier>,
    new_instance: Option<bool>,
}

/// What a raise is answered with: where the intent went, or the options to choose from.
pub(crate) enum Answer {
    Resolved(IntentResolution),
    Choose(Vec<AppIntent>),
}

impl Agent {
    /// Answers a request about raising intents, or gives the request back. Answers to raises
    /// and results go out in the same turn or later, so the response is always `None`.
    pub(crate) fn raise_request(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: AppRequest,
    ) -> ControlFlow<Option<AgentResponse>, AppRequest> {
        if let AppRequest::IntentResultRequest { meta, payload } = request {
            self.take_result(turn, from, &meta, payload);
            return Break(None);
        }
        let raise = match &request {
            AppRequest::RaiseIntentRequest { payload, .. } => Raise {
                intent: Some(&payload.intent),
                context: &payload.context,
                target: payload.app.as_ref(),
                new_instance: payload.new_instance,
            },
            AppRequest::RaiseIntentForContextRequest { payload, .. } => Raise {
                intent: None,
                context: &payload.context,
                target: payload.app.as_ref(),
                new_instance: payload.new_instance,
            },
            _ => return Continue(request),
        };
        let resolved = self.resolve_raise(raise);
        let to = resolved.as_ref().ok().and_then(Resolution::handler);
        if self.may_answer(turn, from, &request, to) {
            self.raise(turn, from, request, resolved);
        }
        Break(None)
    }

    /// Where `raise` would go.
    fn resolve_raise(&self, raise: Raise<'_>) -> Result<Resolution, ResolveError> {
        let context_type = context_type(raise.context);
        let context_type = context_type.map_err(|_| ResolveError::MalformedContext)?;
        let intents = match raise.intent {
            Some(intent) => vec![intent],
            None => self.declared_for(context_type, None),
        };
        self.resolve(&intents, context_type, raise.target, raise.new_instance)
    }

    /// Does what comes of the raise that `request` of `from` is, which `resolved` tells.
    fn raise(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: AppRequest,
        resolved: Result<Resolution, ResolveError>,
    ) {
        let (kind, request, context, said) = match request {
            AppRequest::RaiseIntentRequest { meta, payload } => {
                (RaiseKind::Intent, meta, payload.context, payload.metadata)
            }
            AppRequest::RaiseIntentForContextRequest { meta, payload } => (
                RaiseKind::ForContext,
                meta,
                payload.context,
                payload.metadata,
            ),
            _ => return,
        };
        let asker = Asker {
            from: from.clone(),
            request,
            gone: false,
        };
        let delivery = self.delivery(turn, from, context, said);
        let delivery = delivery.map_err(|_| ResolveError::MalformedContext);
        match delivery.and_then(|delivery| Ok((resolved?, delivery))) {
            Ok((resolution, delivery)) => self.act(turn, asker, kind, resolution, delivery),
            Err(error) => self.answer_raise(turn, &asker, kind, Err(error)),
        }
    }

    /// Delivers, waits, launches or offers the choice, as `resolution` says.
    fn act(
        &mut self,
        turn: &mut Turn<'_>,
        asker: Asker,
        kind: RaiseKind,
        resolution: Resolution,
        delivery: Delivery,
    ) {
        let (instance, app, intent) = match resolution {
            Resolution::Choose(options) => {
                return self.answer_raise(turn, &asker, kind, Ok(Answer::Choose(options)));
            }
            Resolution::Use {
                instance,
                app,
                intent,
            } => (Some(instance), app, intent),
            Resolution::Launch { app, intent } => (None, app, intent),
        };
        let raised = Raised {
            intent,
            delivery,
            kind,
        };
        let listens = |instance: &InstanceId| {
            let connection = self.connections.get(instance);
            connection.is_some_and(|connection| raised.heard_by(connection))
        };
        if let Some(handler) = instance.as_ref().filter(|i| listens(i)) {
            return self.hand_over(turn, &asker, handler, raised);
        }
        if !self.room_to_wait(instance.is_none()) || !self.room_for_result() {
            let failed = Err(ResolveError::IntentDeliveryFailed);
            return self.answer_raise(turn, &asker, kind, failed);
        }
        let launch = || turn.launch(app.clone(), &asker.from, Some(&raised.delivery));
        let instance = instance.unwrap_or_else(launch);
        self.wait(turn, asker, instance, app, Awaits::Intent(raised));
    }

    /// Hands `raised` to `handler`, then tells the raiser where it went. The handler owes the
    /// raiser a result from then on, unless the raiser's page has gone.
    pub(crate) fn hand_over(
        &mut self,
        turn: &mut Turn<'_>,
        asker: &Asker,
        handler: &InstanceId,
        raised: Raised,
    ) {
        let room = self.room_for_result();
        let Some(source) = self.identify(handler).filter(|_| room) else {
            let failed = Err(ResolveError::IntentDeliveryFailed);
            return self.answer_raise(turn, asker, raised.kind, failed);
        };
        let (kind, intent) = (raised.kind, raised.intent.clone());
        let meta = turn.event_meta();
        self.owe(turn, meta.event_uuid.0.clone(), asker, handler);
        turn.send_event(handler, &Arc::new(raised.event(meta, asker)));
        let answer = Ok(Answer::Resolved(IntentResolution { intent, source }));
        self.answer_raise(turn, asker, kind, answer);
    }

    /// Answers a raise, unless the page that raised it has gone.
    pub(crate) fn answer_raise(
        &self,
        turn: &mut Turn<'_>,
        asker: &Asker,
        kind: RaiseKind,
        answer: Result<Answer, ResolveError>,
    ) {
        if asker.gone {
            return;
        }
        let response = |meta| match kind {
            RaiseKind::Intent => AgentResponse::RaiseIntentResponse {
                meta,
                payload: intent_payload(answer),
            },
            RaiseKind::ForContext => AgentResponse::RaiseIntentForContextResponse {
                meta,
                payload: for_context_payload(answer),
            },
        };
        self.answer_later(turn, &asker.from, &asker.request, response);
    }
}

fn intent_payload(answer: Result<Answer, ResolveError>) -> RaiseIntentResponsePayload {
    let error = match answer {
        Ok(Answer::Resolved(intent_resolution)) => {
            return RaiseIntentSuccessResponsePayload { intent_resolution }.into();
        }
        // One intent gives one set of options.
        Ok(Answer::Choose(options)) => match options.into_iter().next() {
            Some(app_intent) => {
                return RaiseIntentNeedsResolutionResponsePayload { app_intent }.into();
            }
            None => ResolveError::NoAppsFound,
        },
        Err(error) => error,
    };
    RaiseIntentErrorResponsePayload {
        error: error.into(),
    }
    .into()
}

fn for_context_payload(
    answer: Result<Answer, ResolveError>,
) -> RaiseIntentForContextResponsePayload {
    match answer {
        Ok(Answer::Resolved(intent_resolution)) => {
            RaiseIntentSuccessResponsePayload { intent_resolution }.into()
        }
        Ok(Answer::Choose(app_intents)) => {
            RaiseIntentForContextNeedsResolutionResponsePayload { app_intents }.into()
        }
        Err(error) => RaiseIntentErrorResponsePayload {
            error: error.into(),
        }
        .into(),
    }
}
