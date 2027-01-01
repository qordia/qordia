//! A fake desk with its bridge open, and clients that join it over a real loopback WebSocket.

use std::sync::{Arc, Mutex};

use futures_util::{SinkExt as _, StreamExt as _};
use qordia_adapter_bridge::{Attach, Clients, Desk, Launcher, Programs, Server, open};
use qordia_auth::fakes::FakeEntropy;
use qordia_core::fakes::FakeClock;
use qordia_core::{AppId, ErrorCode, InstanceId, Timestamp};
use qordia_permissions::Command;
use qordia_policy::{Policies, Read};
use qordia_runtime::{Answer, Bridge as _, Joining, Reply};
use qordia_types::fdc3::AppMetadata;
use qordia_types::{BridgeDesk, BridgeFile, PlatformError};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use url::Url;

pub(crate) type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// What the desk heard, in order. It refuses the app `risk`.
pub(crate) struct FakeDesk {
    heard: Mutex<Vec<String>>,
    clients: Arc<Clients>,
}

impl FakeDesk {
    pub(crate) fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }

    fn hear(&self, what: String) {
        self.heard.lock().unwrap().push(what);
    }
}

impl Desk for FakeDesk {
    fn join(
        &self,
        app: &AppId,
        joining: Joining<'_>,
        attach: Attach<'_>,
    ) -> Result<(InstanceId, AppMetadata), PlatformError> {
        let started = joining.instance.map(|it| format!(" as {it}"));
        let how = if joining.as_agent { " as an agent" } else { "" };
        self.hear(format!("join {app}{}{how}", started.unwrap_or_default()));
        if app.as_str() == "risk" {
            return Err(error(
                ErrorCode::PermissionDenied,
                "the user may not use `risk`",
            ));
        }
        let p1 = InstanceId::parse("p1").unwrap();
        let instance = joining.instance.cloned().unwrap_or(p1);
        // The connection that it had before, if any.
        let again = error(ErrorCode::Conflict, "the program joined again");
        self.clients.disconnect(&instance, &again);
        attach(&instance);
        let metadata = json!({ "appId": app.as_str(), "instanceId": instance.as_str() });
        Ok((instance, serde_json::from_value(metadata).unwrap()))
    }

    fn refused(&self, code: ErrorCode, reason: &str) {
        self.hear(format!("refused {code:?} {reason}"));
    }

    fn post(&self, instance: &InstanceId, json: &str) {
        self.hear(format!("post {instance} {json}"));
    }

    fn call(&self, instance: &InstanceId, command: Command, _args: &Value, reply: Reply) {
        self.hear(format!("call {instance} {}", command.name()));
        reply(Ok(Answer::Passed));
    }

    fn left(&self, instance: &InstanceId) {
        self.hear(format!("left {instance}"));
    }
}

pub(crate) fn error(code: ErrorCode, message: &str) -> PlatformError {
    PlatformError {
        code,
        message: message.to_owned(),
        details: serde_json::Map::new(),
    }
}

pub(crate) struct Bridge {
    pub(crate) server: Server,
    pub(crate) desk: Arc<FakeDesk>,
    pub(crate) clients: Arc<Clients>,
    #[cfg(windows)]
    pub(crate) launcher: Arc<Launcher>,
    /// The bridge file, as programs read it.
    pub(crate) file: BridgeFile,
    pub(crate) folder: TempDir,
}

impl Bridge {
    pub(crate) fn secret(&self, app: &str) -> &str {
        &self.file.apps[app]
    }
}

/// A bridge for the apps `prices` and `risk`, whose file is in a folder of its own.
pub(crate) fn bridge() -> Bridge {
    let clock = Arc::new(FakeClock::new(Timestamp::from_millis(1_796_211_045_123)));
    let clients = Arc::new(Clients::new(clock));
    let desk = Arc::new(FakeDesk {
        heard: Mutex::default(),
        clients: clients.clone(),
    });
    let folder = tempfile::tempdir().unwrap();
    let rules = Policies::parse(&Read::default()).unwrap().native_apps(true);
    let at = Url::from_file_path(folder.path().join("qordia.json")).unwrap();
    let launcher = Arc::new(Launcher::new(Arc::new(FakeEntropy::default()), rules, &at));
    let programs = Programs {
        desk: BridgeDesk {
            id: "acme".to_owned(),
            name: "Acme".to_owned(),
        },
        apps: ["prices", "risk"]
            .map(|app| AppId::parse(app).unwrap())
            .to_vec(),
        folder: folder.path().to_path_buf(),
        launcher: launcher.clone(),
    };
    let server = open(desk.clone(), clients.clone(), programs).unwrap();
    let text = std::fs::read(folder.path().join("acme.json")).unwrap();
    let file = serde_json::from_slice(&text).unwrap();
    Bridge {
        server,
        desk,
        clients,
        #[cfg(windows)]
        launcher,
        file,
        folder,
    }
}

pub(crate) fn text(message: &Value) -> Message {
    Message::text(message.to_string())
}

pub(crate) fn hello(secret: &str) -> Message {
    let meta = json!({ "timestamp": "2026-12-15T10:00:00Z", "connectionAttemptUuid": "a1" });
    let payload = json!({ "protocolVersion": "1.0", "sharedSecret": secret });
    text(&json!({ "type": "WSCPApplicationConnect", "meta": meta, "payload": payload }))
}

pub(crate) fn call(uuid: &str, command: &str) -> Message {
    let meta = json!({ "requestUuid": uuid, "timestamp": "2026-12-15T10:00:00Z" });
    let payload = json!({ "command": command });
    text(&json!({ "type": "qordiaCallRequest", "meta": meta, "payload": payload }))
}

/// Connects to `bridge`, with `header` set as well when given.
pub(crate) async fn connect(
    bridge: &Bridge,
    header: Option<(&'static str, &str)>,
) -> Result<Client, Error> {
    connect_at(bridge.server.url(), header).await
}

pub(crate) async fn connect_at(
    url: &str,
    header: Option<(&'static str, &str)>,
) -> Result<Client, Error> {
    let mut request = url.into_client_request()?;
    if let Some((name, value)) = header {
        request
            .headers_mut()
            .insert(name, HeaderValue::from_str(value).unwrap());
    }
    Ok(tokio_tungstenite::connect_async(request).await?.0)
}

pub(crate) async fn next(client: &mut Client) -> Value {
    loop {
        match client.next().await.unwrap().unwrap() {
            Message::Text(text) => return serde_json::from_str(text.as_str()).unwrap(),
            Message::Close(frame) => panic!("closed: {frame:?}"),
            _ => {}
        }
    }
}

/// The close code the connection ends with.
pub(crate) async fn closed(client: &mut Client) -> Option<u16> {
    loop {
        match client.next().await {
            Some(Ok(Message::Close(frame))) => return frame.map(|f| u16::from(f.code)),
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return None,
        }
    }
}

/// A program that has said hello with `secret`, and the desk's answer.
pub(crate) async fn greeted(bridge: &Bridge, secret: &str) -> (Client, Value) {
    let mut client = connect(bridge, None).await.unwrap();
    client.send(hello(secret)).await.unwrap();
    let answer = next(&mut client).await;
    (client, answer)
}

/// Waits until the desk has heard `count` things.
pub(crate) async fn heard_at_least(desk: &FakeDesk, count: usize) -> Vec<String> {
    for _ in 0..200 {
        let heard = desk.heard();
        if heard.len() >= count {
            return heard;
        }
        tokio::time::sleep(core::time::Duration::from_millis(10)).await;
    }
    desk.heard()
}
