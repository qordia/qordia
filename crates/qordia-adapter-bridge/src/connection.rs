//! One program's connection: the upgrade, the handshake that says which app it is, then its
//! messages both ways until it, or the desk, ends it.

use std::sync::Arc;

use core::time::Duration;

use futures_util::StreamExt as _;
use qordia_core::{AppId, ErrorCode, InstanceId, Limit};
use qordia_fdc3::wscp::{self, Hello};
use qordia_types::fdc3::AppMetadata;
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{StatusCode, header};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use crate::arrival::Arrival;
use crate::clients::{Connection, Receivers};
use crate::close::Close;
use crate::relay::{goodbye, relay, send};
use crate::server::{Greeting, Shared};
use crate::work::{JoinAnswer, Work};

/// How long a program has to upgrade and say who it is.
const HELLO_WAIT: Duration = Duration::from_secs(5);

/// The path at which a program joins as an agent. A runtime from before there was one takes any path.
const AGENT_PATH: &str = "/agent";

pub(crate) type Socket = WebSocketStream<TcpStream>;

/// Serves the connection `stream`, from its upgrade to its end.
pub(crate) async fn serve(stream: TcpStream, greeting: Greeting) {
    let shared = Arc::clone(&greeting.0);
    let shared = &*shared;
    let greeted = timeout(HELLO_WAIT, greet(stream, shared)).await;
    drop(greeting);
    let Ok(Some((mut socket, hello, arrival))) = greeted else {
        return;
    };
    let attempt = Some(hello.attempt.as_str());
    let app = shared.secrets.holder(&hello.secret).cloned();
    let Some(app) = app.or_else(|| shared.launcher.holder(&hello.secret)) else {
        let close = Close::new(
            ErrorCode::Unauthenticated,
            "the secret is not one this desk gave",
        );
        return reject(&mut socket, shared, attempt, &close).await;
    };
    let (connection, receivers) = Connection::new();
    match join(shared, app, arrival, connection).await {
        Some(Ok((instance, metadata))) => {
            // The desk lets an extension's program join once: a refused one may try again.
            shared.launcher.joined(&hello.secret);
            welcome(socket, shared, &hello, &instance, &metadata, receivers).await;
        }
        // The desk has recorded why.
        Some(Err(error)) => refuse(&mut socket, shared, attempt, &Close::of(&error)).await,
        None => {}
    }
}

/// Upgrades `stream`, unless a page in a browser asks or its `Host` is not the bridge's, then
/// reads the program's hello. Gives how it came too. Each refusal is recorded.
async fn greet(stream: TcpStream, shared: &Shared) -> Option<(Socket, Hello, Arrival)> {
    let mut arrival = Arrival::of(&stream);
    let (port, mut refusal) = (shared.port, None);
    let check = |request: &Request, response: Response| {
        arrival.as_agent = request.uri().path() == AGENT_PATH;
        match check(request, port) {
            None => Ok(response),
            Some(close) => {
                let refused = refused_upgrade(&close);
                refusal = Some(close);
                Err(refused)
            }
        }
    };
    let most = Some(Limit::MessageBytes.max());
    let config = WebSocketConfig::default()
        .max_message_size(most)
        .max_frame_size(most);
    let upgraded = tokio_tungstenite::accept_hdr_async_with_config(stream, check, Some(config));
    let Ok(mut socket) = upgraded.await else {
        if let Some(close) = refusal {
            record(shared, &close).await;
        }
        return None;
    };
    let Some(Ok(Message::Text(first))) = socket.next().await else {
        return None;
    };
    match wscp::hello(first.as_str()) {
        Ok(hello) => Some((socket, hello, arrival)),
        Err(error) => {
            let close = Close::new(ErrorCode::InvalidInput, &error.to_string());
            reject(&mut socket, shared, None, &close).await;
            None
        }
    }
}

/// Why the upgrade of `request` is refused, if it is: a page in a browser sends an `Origin`, and
/// one that a rebound name brings here names another `Host`.
fn check(request: &Request, port: u16) -> Option<Close> {
    let headers = request.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    if headers.contains_key(header::ORIGIN) {
        let why = "pages in a browser may not join the desk";
        return Some(Close::new(ErrorCode::PermissionDenied, why));
    }
    let why = "the request does not name the bridge as its host";
    (host != Some(format!("127.0.0.1:{port}").as_str()))
        .then(|| Close::new(ErrorCode::PermissionDenied, why))
}

/// The answer to an upgrade refused because of `close`.
fn refused_upgrade(close: &Close) -> ErrorResponse {
    let mut refused = ErrorResponse::new(Some(close.reason.clone()));
    *refused.status_mut() = StatusCode::from_u16(close.status()).unwrap_or(StatusCode::FORBIDDEN);
    refused
}

/// Asks the desk to let the program of `app` join over `connection`, and waits for its answer.
/// `None` once the desk has gone.
async fn join(
    shared: &Shared,
    app: AppId,
    arrival: Arrival,
    connection: Connection,
) -> Option<JoinAnswer> {
    let (answer, answered) = oneshot::channel();
    let join = Work::Join {
        app,
        arrival,
        connection,
        answer,
    };
    shared.queue.send(join).await.ok()?;
    answered.await.ok()
}

/// Welcomes the program the desk took as `instance`, relays its messages until its connection
/// ends, then tells the desk it left.
async fn welcome(
    mut socket: Socket,
    shared: &Shared,
    hello: &Hello,
    instance: &InstanceId,
    metadata: &AppMetadata,
    receivers: Receivers,
) {
    let welcome = wscp::welcome(&hello.attempt, shared.clients.now(), metadata);
    if send(&mut socket, welcome.into()).await {
        relay(&mut socket, shared, instance, receivers).await;
    }
    // Forgotten first, so nothing more is queued for a connection that has ended.
    shared.clients.forget(instance);
    let left = Work::Left {
        instance: instance.clone(),
    };
    if shared.queue.send(left).await.is_err() {
        tracing::debug!("the desk has gone before a program left it");
    }
}

/// Records why the bridge refuses a program, then refuses it.
async fn reject(socket: &mut Socket, shared: &Shared, attempt: Option<&str>, close: &Close) {
    record(shared, close).await;
    refuse(socket, shared, attempt, close).await;
}

/// Refuses the program: says why, to `attempt` if it said one, and ends the connection.
async fn refuse(socket: &mut Socket, shared: &Shared, attempt: Option<&str>, close: &Close) {
    let refusal = wscp::refusal(attempt, shared.clients.now(), &close.reason);
    if send(socket, refusal.into()).await {
        goodbye(socket, close).await;
    }
}

/// Records that the bridge refused a program before it said which app it is.
async fn record(shared: &Shared, close: &Close) {
    let (code, reason) = (close.error_code, close.reason.clone());
    if shared
        .queue
        .send(Work::Refused { code, reason })
        .await
        .is_err()
    {
        tracing::debug!("the desk has gone before it heard of a refusal");
    }
}
