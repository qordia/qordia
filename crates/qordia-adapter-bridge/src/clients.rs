//! The programs connected to the bridge, as the runtime's `Bridge` port: the desktop agent's
//! messages and the desk's events go into each one's queue, which its connection sends in order.
//! Nothing here blocks: a program whose queue is full reads too slowly, so its connection ends.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use qordia_core::{Clock, ErrorCode, InstanceId, Limit, Timestamp, lock};
use qordia_fdc3::{AgentMessage, Transport};
use qordia_runtime::{Bridge, Event, EventSink};
use qordia_types::PlatformError;
use qordia_types::qordia_call_v1::{QordiaEvent, QordiaEventMeta, QordiaEventType};
use serde_json::Value;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::close::Close;

/// What a connection reads from: the messages to send, and why to end once there is a reason.
pub(crate) struct Receivers {
    pub(crate) out: mpsc::Receiver<Utf8Bytes>,
    pub(crate) closing: watch::Receiver<Option<Close>>,
}

/// One program's connection, as the desk reaches it.
pub(crate) struct Connection {
    out: mpsc::Sender<Utf8Bytes>,
    closing: watch::Sender<Option<Close>>,
}

impl Connection {
    /// A connection with an empty queue, and what it reads from.
    pub(crate) fn new() -> (Self, Receivers) {
        let (out, out_rx) = mpsc::channel(Limit::QueueDepth.max());
        let (closing, closing_rx) = watch::channel(None);
        let receivers = Receivers {
            out: out_rx,
            closing: closing_rx,
        };
        (Self { out, closing }, receivers)
    }

    fn is_closing(&self) -> bool {
        self.closing.borrow().is_some()
    }

    /// Queues `frame`. A program whose queue is full reads too slowly, so its connection ends.
    fn push(&self, frame: Utf8Bytes) {
        if let Err(mpsc::error::TrySendError::Full(_)) = self.out.try_send(frame) {
            let why = "the program reads the desk's messages too slowly";
            self.close(Close::new(ErrorCode::LimitExceeded, why));
        }
    }

    /// Ends the connection because of `close`, unless it is ending already.
    fn close(&self, close: Close) {
        self.closing.send_if_modified(|now| {
            let first = now.is_none();
            if first {
                *now = Some(close);
            }
            first
        });
    }
}

/// The connected programs, by instance.
pub struct Clients {
    connections: Mutex<BTreeMap<InstanceId, Connection>>,
    clock: Arc<dyn Clock>,
}

impl Clients {
    /// No programs yet; what the bridge sends is stamped with the time `clock` tells.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        let connections = Mutex::new(BTreeMap::new());
        Self { connections, clock }
    }

    /// The time now.
    pub(crate) fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Routes `instance`'s messages to `connection`.
    pub(crate) fn attach(&self, instance: &InstanceId, connection: Connection) {
        lock(&self.connections).insert(instance.clone(), connection);
    }

    /// Forgets the connection of `instance`, which has ended.
    pub(crate) fn forget(&self, instance: &InstanceId) {
        lock(&self.connections).remove(instance);
    }

    /// Queues `frame` for `instance`.
    pub(crate) fn push(&self, instance: &InstanceId, frame: Utf8Bytes) {
        if let Some(connection) = lock(&self.connections).get(instance) {
            connection.push(frame);
        }
    }

    /// The `qordiaEvent` of `event`, sent now.
    fn event_frame(&self, event: &Event) -> Option<Utf8Bytes> {
        let Ok(Value::Object(payload)) = serde_json::to_value(event) else {
            return None;
        };
        let frame = QordiaEvent {
            meta: QordiaEventMeta {
                timestamp: self.now().to_iso8601(),
            },
            payload,
            type_: QordiaEventType::QordiaEvent,
        };
        serde_json::to_string(&frame).ok().map(Utf8Bytes::from)
    }
}

impl Transport for Clients {
    fn send(&self, instance: &InstanceId, message: &AgentMessage) {
        let connections = lock(&self.connections);
        let Some(connection) = connections.get(instance).filter(|c| !c.is_closing()) else {
            return;
        };
        match serde_json::to_string(message) {
            Ok(text) => connection.push(text.into()),
            Err(error) => tracing::warn!(%error, "cannot write an FDC3 message"),
        }
    }
}

impl EventSink for Clients {
    fn publish(&self, event: &Event, audience: &[InstanceId]) {
        let connections = lock(&self.connections);
        let open = audience
            .iter()
            .filter_map(|instance| connections.get(instance));
        let open: Vec<&Connection> = open.filter(|c| !c.is_closing()).collect();
        if open.is_empty() {
            return;
        }
        let Some(frame) = self.event_frame(event) else {
            return tracing::warn!("cannot write an event for the bridge");
        };
        for connection in open {
            connection.push(frame.clone());
        }
    }
}

impl Bridge for Clients {
    fn disconnect(&self, instance: &InstanceId, error: &PlatformError) {
        if let Some(connection) = lock(&self.connections).get(instance) {
            connection.close(Close::of(error));
        }
    }
}

#[cfg(test)]
mod tests {
    use qordia_core::fakes::FakeClock;

    use super::*;

    #[test]
    fn a_program_that_reads_too_slowly_is_closed_once_and_one_that_left_hears_nothing() {
        let clients = Clients::new(Arc::new(FakeClock::new(Timestamp::from_millis(0))));
        let (connection, mut receivers) = Connection::new();
        let p1 = InstanceId::parse("p1").unwrap();
        clients.attach(&p1, connection);
        for n in 0..Limit::QueueDepth.max() {
            clients.push(&p1, n.to_string().into());
        }
        assert!(receivers.closing.borrow().is_none());
        clients.push(&p1, "one too many".into());
        let close = receivers.closing.borrow_and_update().clone().unwrap();
        assert_eq!(close.error_code, ErrorCode::LimitExceeded);
        let later = PlatformError {
            code: ErrorCode::Internal,
            message: String::new(),
            details: serde_json::Map::new(),
        };
        clients.disconnect(&p1, &later);
        assert!(
            !receivers.closing.has_changed().unwrap(),
            "the first reason stands"
        );
        assert_eq!(receivers.out.try_recv().unwrap().as_str(), "0");
        clients.forget(&p1);
        clients.push(&p1, "after".into());
        assert_eq!(
            receivers.out.try_recv().unwrap().as_str(),
            "1",
            "only what came before"
        );
    }
}
