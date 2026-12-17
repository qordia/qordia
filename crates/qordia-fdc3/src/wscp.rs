//! The handshake on the desk's local bridge, before any FDC3 message, for every program that
//! connects: the draft FDC3 WebSocket Connection Protocol (WSCP) 1.0, whose messages
//! `schemas/ipc/qordia/wscp.v1.json` copies. The program always connects, so only it sends a
//! secret.

use qordia_core::{CoreError, Limit, Timestamp};
use qordia_types::fdc3::AppMetadata;
use qordia_types::wscp_v1::{
    WscpApplicationConnect, WscpConnectFailed, WscpConnectFailedPayload, WscpConnectFailedType,
    WscpConnectionStepMeta, WscpDesktopAgentConnect, WscpDesktopAgentConnectPayload,
    WscpDesktopAgentConnectType, WscpProtocolVersion,
};
use serde_json::Value;

use crate::apps;

/// What a program said as it connected.
#[derive(Clone, PartialEq, Eq)]
pub struct Hello {
    /// The secret that says who it is.
    pub secret: String,
    /// The `connectionAttemptUuid` the desk's answer names.
    pub attempt: String,
}

/// Never shows the secret.
impl core::fmt::Debug for Hello {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let attempt = &self.attempt;
        f.debug_struct("Hello")
            .field("attempt", attempt)
            .finish_non_exhaustive()
    }
}

/// Why a program's first message is no hello the desk takes.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HelloError {
    /// It is past [`Limit::MessageBytes`].
    #[error(transparent)]
    Limit(#[from] CoreError),
    /// It is not a `WSCPApplicationConnect`. Where it went wrong, and never what it said, which
    /// may be the secret.
    #[error("the first message is not a WSCPApplicationConnect (line {line}, column {column})")]
    Malformed {
        /// The line, from 1.
        line: usize,
        /// The column, from 1.
        column: usize,
    },
    /// It has no `sharedSecret`.
    #[error("the WSCPApplicationConnect has no sharedSecret")]
    NoSecret,
}

/// Reads the first message a program sends.
///
/// # Errors
///
/// [`HelloError`] when it is not a `WSCPApplicationConnect` with a secret.
pub fn hello(json: &str) -> Result<Hello, HelloError> {
    Limit::MessageBytes.check(json.len())?;
    let connect: WscpApplicationConnect =
        serde_json::from_str(json).map_err(|error| HelloError::Malformed {
            line: error.line(),
            column: error.column(),
        })?;
    let secret = connect.payload.shared_secret.ok_or(HelloError::NoSecret)?;
    Ok(Hello {
        secret,
        attempt: connect.meta.connection_attempt_uuid,
    })
}

/// The desk's answer to `attempt` that takes the program as `caller`, at `now`: what FDC3's
/// `getInfo` would tell it.
#[must_use]
pub fn welcome(attempt: &str, now: Timestamp, caller: &AppMetadata) -> String {
    let metadata = serde_json::to_value(apps::implementation(caller));
    let implementation_metadata = match metadata {
        Ok(Value::Object(fields)) => fields,
        _ => serde_json::Map::new(),
    };
    let welcome = WscpDesktopAgentConnect {
        meta: step(attempt, now),
        payload: WscpDesktopAgentConnectPayload {
            implementation_metadata,
            protocol_version: WscpProtocolVersion::X10,
        },
        type_: WscpDesktopAgentConnectType::WscpDesktopAgentConnect,
    };
    serde_json::to_string(&welcome).unwrap_or_default()
}

/// The desk's answer that refuses the program at `now`, saying why: to `attempt`, or to none when
/// its first message could not be read.
#[must_use]
pub fn refusal(attempt: Option<&str>, now: Timestamp, message: &str) -> String {
    let refusal = WscpConnectFailed {
        meta: step(attempt.unwrap_or_default(), now),
        payload: WscpConnectFailedPayload {
            message: Limit::ErrorMessageChars.cut(message),
        },
        type_: WscpConnectFailedType::WscpConnectFailed,
    };
    serde_json::to_string(&refusal).unwrap_or_default()
}

/// The meta of the desk's step in `attempt`, sent at `now`.
fn step(attempt: &str, now: Timestamp) -> WscpConnectionStepMeta {
    WscpConnectionStepMeta {
        connection_attempt_uuid: attempt.to_owned(),
        timestamp: now.to_iso8601(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: Timestamp = Timestamp::from_millis(1_796_211_045_123);

    fn connect(payload: &Value) -> String {
        let meta = json!({ "timestamp": "2026-12-15T10:00:00Z", "connectionAttemptUuid": "a1" });
        json!({ "type": "WSCPApplicationConnect", "payload": payload, "meta": meta }).to_string()
    }

    #[test]
    fn a_hello_gives_its_secret_and_attempt() {
        let said = hello(&connect(
            &json!({ "protocolVersion": "1.0", "sharedSecret": "s" }),
        ));
        let said = said.unwrap();
        assert_eq!(said.secret, "s");
        assert_eq!(said.attempt, "a1");
        let no_secret = hello(&connect(&json!({ "protocolVersion": "1.0" })));
        assert_eq!(no_secret, Err(HelloError::NoSecret));
        let other_version = hello(&connect(
            &json!({ "protocolVersion": "2.0", "sharedSecret": "s" }),
        ));
        assert!(matches!(other_version, Err(HelloError::Malformed { .. })));
        let dacp = json!({ "type": "getInfoRequest", "payload": {}, "meta": {} }).to_string();
        assert!(matches!(hello(&dacp), Err(HelloError::Malformed { .. })));
        let numeric = connect(&json!({ "protocolVersion": "1.0", "sharedSecret": 987_654_321 }));
        let refused = hello(&numeric).unwrap_err().to_string();
        assert!(!refused.contains("987654321"), "{refused}");
        let said = hello(&connect(
            &json!({ "protocolVersion": "1.0", "sharedSecret": "s3" }),
        ));
        assert!(!format!("{said:?}").contains("s3"));
        let huge = "x".repeat(Limit::MessageBytes.max() + 1);
        assert!(matches!(hello(&huge), Err(HelloError::Limit(_))));
    }

    #[test]
    fn the_answers_name_the_attempt_and_never_a_secret() {
        let caller = json!({ "appId": "prices", "instanceId": "p1" });
        let caller: AppMetadata = serde_json::from_value(caller).unwrap();
        let welcome: Value = serde_json::from_str(&welcome("a1", NOW, &caller)).unwrap();
        assert_eq!(welcome["type"], "WSCPDesktopAgentConnect");
        assert_eq!(welcome["meta"]["connectionAttemptUuid"], "a1");
        assert_eq!(welcome["meta"]["timestamp"], NOW.to_iso8601());
        let metadata = &welcome["payload"]["implementationMetadata"];
        assert_eq!(metadata["appMetadata"]["instanceId"], "p1");
        assert_eq!(metadata["fdc3Version"], "3.0");
        assert_eq!(welcome["payload"].get("sharedSecret"), None);
        let refused: Value = serde_json::from_str(&refusal(None, NOW, "no")).unwrap();
        assert_eq!(refused["type"], "WSCPConnectFailed");
        assert_eq!(refused["payload"]["message"], "no");
        assert_eq!(refused["meta"]["connectionAttemptUuid"], "");
    }
}
