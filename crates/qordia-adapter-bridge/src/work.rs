//! The bridge's work for the desk, on a thread of its own: off the network's thread, since the
//! desk may wait for its desktop agent, and in the order the connections gave it, so each
//! program's messages take effect in the order it sent them.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use qordia_core::{AppId, ErrorCode, InstanceId, Limit};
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
use crate::clients::{Clients, Connection};
use crate::desk::Desk;

/// How a program's join went: its instance and metadata, or why the desk refused it.
pub(crate) type JoinAnswer = Result<(InstanceId, AppMetadata), PlatformError>;

/// One piece of work for the desk.
pub(crate) enum Work {
    /// A program that gave the secret of `app` joins over `connection`.
    Join {
        app: AppId,
        arrival: Arrival,
        connection: Connection,
        answer: oneshot::Sender<JoinAnswer>,
    },
    /// The bridge refused a program before it said which app it is.
    Refused { code: ErrorCode, reason: String },
    /// An FDC3 message from the program `instance`.
    Post {
        instance: InstanceId,
        text: Utf8Bytes,
    },
    /// A call from the program `instance`.
    Call {
        instance: InstanceId,
        request: QordiaCallRequest,
    },
    /// The call `uuid` from the program `instance`, which cannot be read because of `why`.
    Unreadable {
        instance: InstanceId,
        uuid: String,
        why: String,
    },
    /// The connection of the program `instance` has ended, and the bridge has forgotten it.
    Left { instance: InstanceId },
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
                app,
                arrival,
                connection,
                answer,
            } => self.join(&app, &arrival, connection, answer),
            Work::Refused { code, reason } => self.desk.refused(code, &reason),
            Work::Post { instance, text } => self.desk.post(&instance, text.as_str()),
            Work::Call { instance, request } => self.call(&instance, request),
            Work::Unreadable {
                instance,
                uuid,
                why,
            } => {
                let unreadable = RuntimeError::BadCall(format!("the call cannot be read: {why}"));
                self.replier(&instance, uuid)(Err(to_platform_error(&unreadable)));
            }
            Work::Left { instance } => self.desk.left(&instance),
        }
    }

    /// The program joins, and its connection hears how it went. One that ended meanwhile leaves.
    fn join(
        &self,
        app: &AppId,
        arrival: &Arrival,
        connection: Connection,
        answer: oneshot::Sender<JoinAnswer>,
    ) {
        let mut attached = None;
        let attach = |instance: &InstanceId| {
            self.clients.attach(instance, connection);
            attached = Some(instance.clone());
        };
        let joining = Joining {
            as_agent: arrival.as_agent,
            chain: &|| arrival.chain(),
        };
        match self.desk.join(app, joining, Box::new(attach)) {
            Ok((instance, metadata)) => {
                if answer.send(Ok((instance.clone(), metadata))).is_err() {
                    self.clients.forget(&instance);
                    self.desk.left(&instance);
                }
            }
            Err(error) => {
                if let Some(instance) = attached {
                    self.clients.forget(&instance);
                }
                // A connection that has ended needs no answer.
                answer.send(Err(error)).ok();
            }
        }
    }

    /// What sends the program `instance` the answer to its call `uuid`.
    fn replier(&self, instance: &InstanceId, uuid: String) -> Reply {
        let (clients, me) = (Arc::clone(&self.clients), instance.clone());
        Box::new(move |answer: Result<Answer, PlatformError>| {
            if let Some(frame) = response(&clients, uuid, answer) {
                clients.push(&me, frame);
            }
        })
    }

    /// Runs `request` for the program `instance`, and sends it the answer.
    fn call(&self, instance: &InstanceId, request: QordiaCallRequest) {
        let reply = self.replier(instance, request.meta.request_uuid);
        let name = request.payload.command;
        let Some(command) = Command::named(&name) else {
            let unknown = RuntimeError::BadCall(format!("the desk has no command `{name}`"));
            return reply(Err(to_platform_error(&unknown)));
        };
        let args = Value::Object(request.payload.args);
        self.desk.call(instance, command, &args, reply);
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
