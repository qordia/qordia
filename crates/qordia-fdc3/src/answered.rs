//! What the agent's responses say, for the runtime when it asks for something in an instance's
//! name.

use qordia_core::{Classify, ErrorCode};
use qordia_types::fdc3::AgentResponse;
use serde::Deserialize;
use serde_json::{Map, Value};

/// A JSON object.
type Fields = Map<String, Value>;

/// What a response says.
#[derive(Debug)]
pub struct Answered {
    /// The `requestUuid` of the request it answers.
    pub request: String,
    /// Its type, such as `getCurrentContextResponse`.
    pub kind: String,
    /// What it brings, or the error.
    pub outcome: Result<Brought, Failed>,
}

/// What a response with no error brings.
#[derive(Debug)]
pub struct Brought(Fields);

/// The FDC3 error in a response.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the desktop agent answered `{0}`")]
pub struct Failed(String);

impl Classify for Failed {
    fn code(&self) -> ErrorCode {
        match self.0.as_str() {
            "AccessDenied" => ErrorCode::PermissionDenied,
            "NoChannelFound" | "NoAppsFound" => ErrorCode::NotFound,
            "MalformedContext" => ErrorCode::InvalidInput,
            _ => ErrorCode::Unavailable,
        }
    }
}

impl Answered {
    /// What `response` says.
    #[must_use]
    pub fn by(response: &AgentResponse) -> Option<Self> {
        #[derive(Deserialize)]
        struct Message {
            #[serde(rename = "type")]
            kind: String,
            meta: Meta,
            payload: Fields,
        }
        #[derive(Deserialize)]
        struct Meta {
            #[serde(rename = "requestUuid")]
            request: String,
        }
        let message = serde_json::to_value(response).ok()?;
        let Message {
            kind,
            meta,
            payload,
        } = serde_json::from_value(message).ok()?;
        let error = payload.get("error").and_then(Value::as_str);
        let outcome = match error {
            Some(error) => Err(Failed(error.to_owned())),
            None => Ok(Brought(payload)),
        };
        Some(Self {
            request: meta.request,
            kind,
            outcome,
        })
    }

    /// The type of the response to the same request that follows this one, if one does: the first
    /// to a raise says who handles the intent, and the next brings its result. One that leaves a
    /// choice of apps has no result.
    #[must_use]
    pub fn followed_by(&self) -> Option<&'static str> {
        let raise = ["raiseIntentResponse", "raiseIntentForContextResponse"];
        let resolved = |Brought(payload): &Brought| payload.contains_key("intentResolution");
        let follows = self.outcome.as_ref().is_ok_and(resolved);
        (follows && raise.contains(&self.kind.as_str())).then_some("raiseIntentResultResponse")
    }

    /// Whether an answer of this type is about a context: not one that says that an app opened, or
    /// that a context is shared.
    #[must_use]
    pub fn brings_context(&self) -> bool {
        !matches!(self.kind.as_str(), "openResponse" | "broadcastResponse")
    }
}

impl Brought {
    /// The context in it, if there is one, from a channel or as the result of an intent, and what
    /// the agent says about the context.
    #[must_use]
    pub fn context(self) -> Option<(Fields, Option<Fields>)> {
        let Self(mut payload) = self;
        if let Some(mut result) = take(&mut payload, "intentResult") {
            let context = take(&mut result, "context")?;
            Some((context, take(&mut payload, "resultMetadata")))
        } else {
            let context = take(&mut payload, "context")?;
            Some((context, take(&mut payload, "metadata")))
        }
    }
}

impl From<Brought> for Value {
    fn from(Brought(payload): Brought) -> Self {
        Self::Object(payload)
    }
}

/// The object at `field`, taken out of `fields`.
fn take(fields: &mut Fields, field: &str) -> Option<Fields> {
    serde_json::from_value(fields.remove(field)?).ok()
}
