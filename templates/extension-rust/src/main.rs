//! The program of the extension `acme.pricer-rust`. The desk starts it once its user signs in, with
//! the address of its bridge in `QORDIA_BRIDGE_URL` and a secret to join it with once in
//! `QORDIA_BRIDGE_SECRET`, and stops it as they sign out. It prices each instrument raised with the
//! intent `GetPrice`. The messages are FDC3's, as <https://qordia.app/docs/bridge> describes.

use std::env;
use std::error::Error;
use std::net::TcpStream;
use std::process::ExitCode;

use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};
use uuid::Uuid;

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;
type Failure = Box<dyn Error>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pricer: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Joins the desk, then answers each `GetPrice` raised at it until the desk ends the connection.
/// It never joins again by itself: the desk starts it again if it should run.
fn run() -> Result<(), Failure> {
    let url = env::var("QORDIA_BRIDGE_URL")?;
    let secret = env::var("QORDIA_BRIDGE_SECRET")?;
    let (mut socket, _) = tungstenite::connect(url)?;
    let hello = json!({
        "type": "WSCPApplicationConnect",
        "meta": { "timestamp": now()?, "connectionAttemptUuid": Uuid::new_v4().to_string() },
        "payload": { "protocolVersion": "1.0", "sharedSecret": secret },
    });
    send(&mut socket, &hello)?;
    let welcome = receive(&mut socket)?.ok_or("the desk closed the connection")?;
    if welcome["type"] != "WSCPDesktopAgentConnect" {
        return Err(format!("the desk refused it: {}", welcome["payload"]["message"]).into());
    }
    let listen = json!({ "intent": "GetPrice" });
    send(&mut socket, &request("addIntentListenerRequest", &listen)?)?;
    while let Some(message) = receive(&mut socket)? {
        if message["type"] == "intentEvent" {
            let result = json!({
                "intentEventUuid": message["meta"]["eventUuid"],
                "raiseIntentRequestUuid": message["payload"]["raiseIntentRequestUuid"],
                "intentResult": { "context": price(&message["payload"]["context"]) },
            });
            send(&mut socket, &request("intentResultRequest", &result)?)?;
        }
    }
    Ok(())
}

fn price(instrument: &Value) -> Value {
    let id = instrument.get("id").cloned().unwrap_or_else(|| json!({}));
    json!({ "type": "acme.price", "id": id, "value": 412 })
}

fn request(kind: &str, payload: &Value) -> Result<Value, Failure> {
    Ok(json!({
        "type": kind,
        "meta": { "requestUuid": Uuid::new_v4().to_string(), "timestamp": now()? },
        "payload": payload,
    }))
}

fn send(socket: &mut Socket, message: &Value) -> Result<(), Failure> {
    socket.send(Message::text(message.to_string()))?;
    Ok(())
}

/// The next message from the desk, or `None` once it closed the connection.
fn receive(socket: &mut Socket) -> Result<Option<Value>, Failure> {
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => return Ok(Some(serde_json::from_str(&text)?)),
            Ok(Message::Close(_)) | Err(tungstenite::Error::ConnectionClosed) => return Ok(None),
            Ok(_) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

fn now() -> Result<String, Failure> {
    Ok(OffsetDateTime::now_utc().format(&Rfc3339)?)
}
