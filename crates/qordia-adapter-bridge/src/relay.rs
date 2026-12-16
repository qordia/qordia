//! A joined program's messages, both ways: what it sends goes to the desk by its type, and what
//! the desk queues for it goes out in order, until it or the desk ends the connection.

use core::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use qordia_core::{ErrorCode, InstanceId, Limit};
use qordia_types::qordia_call_v1::QordiaCallRequestType;
use qordia_types::wscp_v1::WscpGoodbyeType;
use serde::Deserialize;
use serde::de::IgnoredAny;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes};

use crate::clients::Receivers;
use crate::close::Close;
use crate::connection::Socket;
use crate::server::Shared;
use crate::work::Work;

/// How long a program has to take a message: one that takes none for longer has stopped reading.
const SEND_WAIT: Duration = Duration::from_secs(10);

/// The type of a message from a program, as the schemas name the two the bridge takes itself.
#[derive(Deserialize)]
#[serde(untagged)]
enum Kind {
    Goodbye(WscpGoodbyeType),
    Call(QordiaCallRequestType),
    Other(IgnoredAny),
}

/// A message, read for its type only.
#[derive(Deserialize)]
struct Typed {
    #[serde(rename = "type")]
    kind: Kind,
}

/// A call, read only for which call it is.
#[derive(Deserialize)]
struct Asked {
    meta: AskedMeta,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskedMeta {
    request_uuid: String,
}

/// Relays the messages of the program `instance` until its connection ends.
pub(crate) async fn relay(
    socket: &mut Socket,
    shared: &Shared,
    instance: &InstanceId,
    receivers: Receivers,
) {
    let Receivers {
        mut out,
        mut closing,
    } = receivers;
    loop {
        tokio::select! {
            biased;
            changed = closing.changed() => {
                let close = changed.ok().and_then(|()| closing.borrow().clone());
                flush(socket, &mut out).await;
                return goodbye(socket, &close.unwrap_or_else(desk_closed)).await;
            }
            queued = out.recv() => {
                let Some(frame) = queued else { return };
                if !send(socket, frame).await {
                    return;
                }
            }
            inbound = socket.next() => match inbound {
                Some(Ok(Message::Text(text))) => {
                    let Some(work) = route(instance, text) else { return };
                    if shared.queue.send(work).await.is_err() {
                        return goodbye(socket, &desk_closed()).await;
                    }
                }
                Some(Ok(Message::Binary(_))) => {
                    let close = Close::new(ErrorCode::InvalidInput, "the bridge takes text messages only");
                    return goodbye(socket, &close).await;
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return,
            },
        }
    }
}

/// The work for `text` from the program `instance`: a call, or else an FDC3 message. `None` when
/// the program says goodbye.
fn route(instance: &InstanceId, text: Utf8Bytes) -> Option<Work> {
    let instance = instance.clone();
    let kind = serde_json::from_str::<Typed>(text.as_str()).map(|typed| typed.kind);
    match kind {
        Ok(Kind::Goodbye(WscpGoodbyeType::WscpGoodbye)) => None,
        Ok(Kind::Call(QordiaCallRequestType::QordiaCallRequest)) => Some(call(instance, text)),
        Ok(Kind::Other(IgnoredAny)) | Err(_) => Some(Work::Post { instance, text }),
    }
}

/// The work for the call in `text`. One that cannot be read is answered with why, if it says
/// which call it is; otherwise it goes to the agent, which answers no message it cannot read.
fn call(instance: InstanceId, text: Utf8Bytes) -> Work {
    let error = match serde_json::from_str(text.as_str()) {
        Ok(request) => return Work::Call { instance, request },
        Err(error) => error,
    };
    match serde_json::from_str::<Asked>(text.as_str()) {
        Ok(asked) => Work::Unreadable {
            instance,
            uuid: asked.meta.request_uuid,
            why: error.to_string(),
        },
        Err(_) => Work::Post { instance, text },
    }
}

/// Why a connection ends when the desk does.
fn desk_closed() -> Close {
    Close::new(ErrorCode::Unavailable, "the desk has closed")
}

/// Sends what the desk queued for the program before it ended the connection, such as the event
/// that says why.
async fn flush(socket: &mut Socket, out: &mut mpsc::Receiver<Utf8Bytes>) {
    for _ in 0..Limit::QueueDepth.max() {
        let Ok(frame) = out.try_recv() else { return };
        if !send(socket, frame).await {
            return;
        }
    }
}

/// Sends `frame`; false if the program has gone or stopped reading.
pub(crate) async fn send(socket: &mut Socket, frame: Utf8Bytes) -> bool {
    let sent = tokio::time::timeout(SEND_WAIT, socket.send(Message::Text(frame))).await;
    matches!(sent, Ok(Ok(())))
}

/// Ends the connection for `close`.
pub(crate) async fn goodbye(socket: &mut Socket, close: &Close) {
    let frame = CloseFrame {
        code: CloseCode::from(close.code()),
        reason: close.reason.clone().into(),
    };
    let closed = tokio::time::timeout(SEND_WAIT, socket.close(Some(frame))).await;
    if !matches!(closed, Ok(Ok(()))) {
        tracing::debug!("a program that had gone or stopped reading missed why it was closed");
    }
}
