//! Contexts on channels: broadcasts, context listeners, the current context, and app
//! channels.

use std::ops::ControlFlow::{self, Break, Continue};
use std::sync::Arc;

use qordia_core::{InstanceId, Limit, Timestamp};
use qordia_types::fdc3::{
    AddContextListenerErrorResponsePayload, AddContextListenerRequestPayload,
    AddContextListenerResponsePayload, AddContextListenerSuccessResponsePayload, AgentEvent,
    AgentResponse, AgentResponsePayload, AppRequest, BroadcastEventPayload,
    BroadcastRequestPayload, ChannelError, ClearContextRequestPayload, ContextClearedEventPayload,
    Fdc3EventType, GetCurrentContextErrorResponsePayload, GetCurrentContextRequestPayload,
    GetCurrentContextResponsePayload, GetCurrentContextSuccessResponsePayload,
    GetOrCreateChannelErrorResponsePayload, GetOrCreateChannelResponsePayload,
    GetOrCreateChannelSuccessResponsePayload, ListenerUuid,
};

use crate::agent::Agent;
use crate::codec;
use crate::connection::Listener;
use crate::delivery::Delivery;
use crate::judge::Given;
use crate::private::PrivateEvent;
use crate::turn::Turn;

impl Agent {
    /// Answers a context request that `from` sent at `arrived`, or gives the request back. A
    /// held broadcast is answered once released.
    pub(crate) fn context_request(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: AppRequest,
        arrived: Timestamp,
    ) -> ControlFlow<Option<AgentResponse>, AppRequest> {
        Break(Some(match request {
            AppRequest::BroadcastRequest { meta, payload } => {
                return Break(self.broadcast(turn, from, meta, payload, arrived));
            }
            AppRequest::ClearContextRequest { meta, payload } => {
                AgentResponse::ClearContextResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: codec::done(self.clear(turn, from, payload)),
                }
            }
            AppRequest::AddContextListenerRequest { meta, payload } => {
                AgentResponse::AddContextListenerResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: self.add_context_listener(turn, from, payload),
                }
            }
            AppRequest::ContextListenerUnsubscribeRequest { meta, payload } => {
                AgentResponse::ContextListenerUnsubscribeResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: self.remove_context_listener(turn, from, &payload.listener_uuid),
                }
            }
            AppRequest::GetCurrentContextRequest { meta, payload } => {
                AgentResponse::GetCurrentContextResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: self.current_context(turn, from, &payload),
                }
            }
            AppRequest::GetOrCreateChannelRequest { meta, payload } => {
                AgentResponse::GetOrCreateChannelResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: self.get_or_create_channel(&payload.channel_id),
                }
            }
            other => return Continue(other),
        }))
    }

    /// The channel a broadcast from `from` is for, and what it delivers.
    ///
    /// # Errors
    ///
    /// When `from` may not use the channel, or the context cannot be delivered.
    pub(crate) fn broadcast_delivery(
        &self,
        turn: &Turn<'_>,
        from: &InstanceId,
        payload: BroadcastRequestPayload,
    ) -> Result<(String, Delivery), ChannelError> {
        let id = payload.channel_id;
        self.channels.usable(&id, from)?;
        let delivery = self.delivery(turn, from, payload.context, payload.metadata)?;
        Ok((id, delivery))
    }

    /// Sends a context `from` broadcast on the channel `id` to every other instance listening
    /// there for its type that may have it, once each, then keeps it as the channel's latest of that type.
    pub(crate) fn send_broadcast(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        id: &str,
        delivery: Delivery,
    ) {
        let event = |turn: &Turn<'_>| {
            Arc::new(AgentEvent::BroadcastEvent {
                meta: turn.event_meta(),
                payload: BroadcastEventPayload {
                    channel_id: Some(id.to_owned()),
                    context: delivery.context.clone(),
                    metadata: delivery.metadata.clone(),
                },
            })
        };
        let given = given(
            id,
            Some(&delivery.context_type),
            &delivery.metadata.source.app_id,
        );
        let mut sent = None;
        for (instance, connection) in &self.connections {
            if instance != from
                && connection.listens(id, &delivery.context_type)
                && turn.judge().gives(&connection.metadata.app_id, given)
            {
                let event = sent.get_or_insert_with(|| event(turn));
                turn.send_event(instance, event);
            }
        }
        if let Some(channel) = self.channels.get_mut(id) {
            channel.keep(delivery);
        }
    }

    /// Forgets the channel's context of one type, or all of them, and tells every other instance
    /// that listens for that on the channel and may know of it.
    fn clear(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        payload: ClearContextRequestPayload,
    ) -> Result<(), ChannelError> {
        let (id, context_type) = (payload.channel_id, payload.context_type);
        self.channels.usable(&id, from)?;
        if let Some(channel) = self.channels.get_mut(&id) {
            channel.clear(context_type.as_deref());
        }
        let source = self.identify(from).ok_or(ChannelError::AccessDenied)?;
        let payload = ContextClearedEventPayload {
            channel_id: Some(id.clone()),
            context_type: context_type.clone(),
        };
        let meta = turn.event_meta();
        let event = Arc::new(AgentEvent::ContextClearedEvent { meta, payload });
        let given = given(&id, context_type.as_deref(), &source.app_id);
        for (instance, connection) in &self.connections {
            if instance != from
                && connection.hears(Fdc3EventType::ContextCleared, &id)
                && turn.judge().gives(&connection.metadata.app_id, given)
            {
                turn.send_event(instance, &event);
            }
        }
        Ok(())
    }

    fn add_context_listener(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        payload: AddContextListenerRequestPayload,
    ) -> AddContextListenerResponsePayload {
        match self.listen(turn, from, payload) {
            Ok(listener_uuid) => AddContextListenerSuccessResponsePayload { listener_uuid }.into(),
            Err(error) => AddContextListenerErrorResponsePayload { error }.into(),
        }
    }

    fn listen(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        payload: AddContextListenerRequestPayload,
    ) -> Result<ListenerUuid, ChannelError> {
        let (channel, types) = codec::listener_scope(payload)?;
        if let Some(id) = &channel {
            self.channels.usable(id, from)?;
            let on_channel: usize = self.connections.values().map(|c| c.on_channel(id)).sum();
            Limit::ListenersPerChannel
                .check(on_channel + 1)
                .map_err(|_| ChannelError::CreationFailed)?;
        }
        let listener = Listener::Context {
            channel: channel.clone(),
            types: types.clone(),
        };
        let uuid = self.add_listener(turn, from, listener)?;
        if let Some(id) = channel {
            let event = PrivateEvent::AddContextListener(types);
            self.notify_private(turn, from, &id, &event);
        }
        Ok(uuid)
    }

    fn remove_context_listener(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        uuid: &ListenerUuid,
    ) -> AgentResponsePayload {
        let removed = self.unsubscribe(from, uuid, |l| matches!(l, Listener::Context { .. }));
        if let Some(Listener::Context {
            channel: Some(id),
            types,
        }) = removed
        {
            self.notify_private(turn, from, &id, &PrivateEvent::Unsubscribe(types));
        }
        codec::empty()
    }

    /// `getCurrentContext`: the latest context on a channel that `from` may read.
    fn current_context(
        &self,
        turn: &Turn<'_>,
        from: &InstanceId,
        payload: &GetCurrentContextRequestPayload,
    ) -> GetCurrentContextResponsePayload {
        let id = &payload.channel_id;
        let may_read = |kept: &Delivery| {
            let reader = self.connections.get(from);
            let given = given(id, Some(&kept.context_type), &kept.metadata.source.app_id);
            reader.is_some_and(|reader| turn.judge().gives(&reader.metadata.app_id, given))
        };
        match self.channels.usable(id, from) {
            Ok(channel) => {
                let current = channel.current(payload.context_type.as_deref(), may_read);
                GetCurrentContextSuccessResponsePayload {
                    context: current.map(|current| current.context.clone()),
                    metadata: current.map(|current| current.metadata.clone()),
                }
                .into()
            }
            Err(error) => GetCurrentContextErrorResponsePayload { error }.into(),
        }
    }

    fn get_or_create_channel(&mut self, id: &str) -> GetOrCreateChannelResponsePayload {
        match self.channels.get_or_create(id) {
            Ok(channel) => GetOrCreateChannelSuccessResponsePayload { channel }.into(),
            Err(error) => GetOrCreateChannelErrorResponsePayload { error }.into(),
        }
    }
}

/// A context of `context_type`, or all of them, that `source` sent or cleared on `channel`.
const fn given<'a>(channel: &'a str, context_type: Option<&'a str>, source: &'a str) -> Given<'a> {
    Given::Context {
        channel,
        context_type,
        source,
    }
}
