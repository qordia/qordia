//! The bridge's work for the desk, on a thread of its own: off the network's thread, since the
//! desk may wait for its desktop agent, and in the order the connections gave it, so each
//! program's messages take effect in the order it sent them.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use qordia_core::{ErrorCode, InstanceId, Limit};
use qordia_permissions::Command;
use qordia_runtime::{Answer, Joining, Reply, RuntimeError, to_platform_error};
use qordia_types::PlatformError;
use qordia_types::fdc3::AppMetadata;
use qordia_types::qordia_call_v1::{
    QordiaCallMeta, QordiaCallRequest, QordiaCallResponse, QordiaCallResponsePayload,
    QordiaCallResponseType,
};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::arrival::Arrival;
use crate::clients::{Clients, Connection, Line};
use crate::desk::Desk;
use crate::secrets::Holder;

/// How a program's join went: its connection and metadata, or why the desk refused it.
pub(crate) type JoinAnswer = Result<(Line, AppMetadata), PlatformError>;

/// One piece of work for the desk.
pub(crate) enum Work {
    /// The `holder` of the secret that a program gave joins over `connection`.
    Join {
        holder: Holder,
        arrival: Arrival,
        connection: Connection,
        answer: oneshot::Sender<JoinAnswer>,
    },
    /// The bridge refused a program before it said which app it is.
    Refused { code: ErrorCode, reason: String },
    /// What came over the connection of a program that joined.
    From(Line, Sent),
}

/// What comes over a program's connection.
pub(crate) enum Sent {
    /// An FDC3 message.
    Post(Utf8Bytes),
    /// A call.
    Call(QordiaCallRequest),
    /// The call `uuid`, which cannot be read because of `why`.
    Unreadable { uuid: String, why: String },
    /// Its end. The bridge has forgotten it.
    Left,
}

/// What the work for the desk needs.
pub(crate) struct Worker {
    pub(crate) desk: Arc<dyn Desk>,
    pub(crate) clients: Arc<Clients>,
}

/// Starts the thread that does the work queued, until no connection or server can queue more.
pub(crate) fn start(worker: Worker) -> io::Result<(mpsc::Sender<Work>, JoinHandle<()>)> {
    let (queue, mut work) = mpsc::channel(Limit::QueueDepth.max());
    let thread = thread::Builder::new().name("qordia-bridge-work".to_owned());
    let working = move || {
        while let Some(next) = work.blocking_recv() {
            worker.run(next);
        }
    };
    Ok((queue, thread.spawn(working)?))
}

impl Worker {
    fn run(&self, work: Work) {
        match work {
            Work::Join {
                holder,
                arrival,
                connection,
                answer,
            } => self.join(&holder, &arrival, connection, answer),
            Work::Refused { code, reason } => self.desk.refused(code, &reason),
            // The program it is from is on another connection now.
            Work::From(line, _) if self.clients.is_replaced(&line) => {}
            Work::From(line, sent) => self.take(&line, sent),
        }
    }

    /// Does what `sent` over the connection `line` asks for.
    fn take(&self, line: &Line, sent: Sent) {
        match sent {
            Sent::Post(text) => self.desk.post(&line.instance, text.as_str()),
            Sent::Call(request) => self.call(line, request),
            Sent::Unreadable { uuid, why } => {
                let unreadable = RuntimeError::BadCall(format!("the call cannot be read: {why}"));
                self.replier(line, uuid)(Err(to_platform_error(&unreadable)));
            }
            Sent::Left => self.desk.left(&line.instance),
        }
    }

    /// The program joins, and its connection hears how it went. One that ended meanwhile leaves.
    fn join(
        &self,
        holder: &Holder,
        arrival: &Arrival,
        connection: Connection,
        answer: oneshot::Sender<JoinAnswer>,
    ) {
        let connection = Arc::new(connection);
        let line = |instance: &InstanceId| Line {
            instance: instance.clone(),
            connection: Arc::clone(&connection),
        };
        let mut attached = None;
        let attach = |instance: &InstanceId| {
            let line = line(instance);
            self.clients.attach(&line);
            attached = Some(line);
        };
        let joining = Joining {
            instance: holder.instance.as_ref(),
            as_agent: arrival.as_agent,
            chain: &|| arrival.chain(),
        };
        match self.desk.join(&holder.app, joining, Box::new(attach)) {
            Ok((instance, metadata)) => {
                let line = line(&instance);
                if answer.send(Ok((line.clone(), metadata))).is_err() {
                    self.clients.forget(&line);
                    self.desk.left(&instance);
                }
            }
            Err(error) => {
                if let Some(line) = attached {
                    self.clients.forget(&line);
                }
                // A connection that has ended needs no answer.
                answer.send(Err(error)).ok();
            }
        }
    }

    /// What sends the program on the connection `line` the answer to its call `uuid`.
    fn replier(&self, line: &Line, uuid: String) -> Reply {
        let (clients, line) = (Arc::clone(&self.clients), line.clone());
        Box::new(move |answer: Result<Answer, PlatformError>| {
            if let Some(frame) = response(&clients, uuid, answer) {
                line.connection.push(frame);
            }
        })
    }

    /// Runs `request`, which came over the connection `line`, and sends the answer there.
    fn call(&self, line: &Line, request: QordiaCallRequest) {
        let reply = self.replier(line, request.meta.request_uuid);
        let name = request.payload.command;
        let Some(command) = Command::named(&name) else {
            let unknown = RuntimeError::BadCall(format!("the desk has no command `{name}`"));
            return reply(Err(to_platform_error(&unknown)));
        };
        let args = Value::Object(request.payload.args);
        self.desk.call(&line.instance, command, &args, reply);
    }
}

/// The `qordiaCallResponse` that gives `answer` to the call `uuid`, sent now.
fn response(
    clients: &Clients,
    uuid: String,
    answer: Result<Answer, PlatformError>,
) -> Option<Utf8Bytes> {
    let (result, error) = match answer {
        Ok(answer) => (Some(serde_json::to_value(answer).ok()?), None),
        Err(error) => (None, Some(error)),
    };
    let response = QordiaCallResponse {
        meta: QordiaCallMeta {
            request_uuid: uuid,
            timestamp: clients.now().to_iso8601(),
        },
        payload: QordiaCallResponsePayload { error, result },
        type_: QordiaCallResponseType::QordiaCallResponse,
    };
    serde_json::to_string(&response).ok().map(Utf8Bytes::from)
}
