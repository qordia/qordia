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
    pub(crate) fn push(&self, frame: Utf8Bytes) {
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

/// Which connection of which program something came over. A program that joins again has another, and
/// what came over the one before counts for nothing.
#[derive(Clone)]
pub(crate) struct Line {
    pub(crate) instance: InstanceId,
    pub(crate) connection: Arc<Connection>,
}

/// The connected programs, by instance.
pub struct Clients {
    connections: Mutex<BTreeMap<InstanceId, Arc<Connection>>>,
    clock: Arc<dyn Clock>,
}

impl Clients {
    /// No programs yet; what the bridge sends is stamped with the time `clock` tells.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            connections: Mutex::default(),
            clock,
        }
    }

    /// The time now.
    pub(crate) fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Routes the program's messages to this connection.
    pub(crate) fn attach(&self, line: &Line) {
        let connection = Arc::clone(&line.connection);
        lock(&self.connections).insert(line.instance.clone(), connection);
    }

    /// Whether the program has joined again since over another connection than `line`.
    pub(crate) fn is_replaced(&self, line: &Line) -> bool {
        let connections = lock(&self.connections);
        let now = connections.get(&line.instance);
        now.is_some_and(|now| !Arc::ptr_eq(now, &line.connection))
    }

    /// Forgets the connection `line`, which has ended.
    pub(crate) fn forget(&self, line: &Line) {
        let mut connections = lock(&self.connections);
        let now = connections.get(&line.instance);
        if now.is_some_and(|now| Arc::ptr_eq(now, &line.connection)) {
            connections.remove(&line.instance);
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
        let open = audience.iter().filter_map(|it| connections.get(it));
        let open: Vec<_> = open.filter(|c| !c.is_closing()).collect();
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

    fn clients() -> Clients {
        Clients::new(Arc::new(FakeClock::new(Timestamp::from_millis(0))))
    }

    /// The program `p1` joins over a connection of its own.
    fn joined(clients: &Clients) -> (Line, Receivers) {
        let (connection, receivers) = Connection::new();
        let line = Line {
            instance: InstanceId::parse("p1").unwrap(),
            connection: Arc::new(connection),
        };
        clients.attach(&line);
        (line, receivers)
    }

    fn error() -> PlatformError {
        PlatformError {
            code: ErrorCode::Internal,
            message: String::new(),
            details: serde_json::Map::new(),
        }
    }

    #[test]
    fn a_program_that_reads_too_slowly_is_closed_once() {
        let clients = clients();
        let (line, mut receivers) = joined(&clients);
        for n in 0..Limit::QueueDepth.max() {
            line.connection.push(n.to_string().into());
        }
        assert!(receivers.closing.borrow().is_none());
        line.connection.push("one too many".into());
        let close = receivers.closing.borrow_and_update().clone().unwrap();
        assert_eq!(close.error_code, ErrorCode::LimitExceeded);
        clients.disconnect(&line.instance, &error());
        assert!(
            !receivers.closing.has_changed().unwrap(),
            "the first reason stands"
        );
        assert_eq!(receivers.out.try_recv().unwrap().as_str(), "0");
    }

    #[test]
    fn a_program_that_joins_again_leaves_nothing_to_the_connection_it_had() {
        let clients = clients();
        let (first, _before) = joined(&clients);
        assert!(!clients.is_replaced(&first));
        let (second, now) = joined(&clients);
        assert!(clients.is_replaced(&first) && !clients.is_replaced(&second));
        clients.forget(&first);
        assert!(clients.is_replaced(&first), "the other one is there still");
        clients.forget(&second);
        assert!(!clients.is_replaced(&first), "nothing took its place now");
        clients.disconnect(&second.instance, &error());
        assert!(!now.closing.has_changed().unwrap(), "it has left");
    }
}
