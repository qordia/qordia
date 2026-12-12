//! What the test desk reports of each input, as JSON for the test kit.

use qordia_core::InstanceId;
use qordia_runtime::Answer;
use qordia_types::PlatformError;
use serde::Serialize;
use serde_json::Value;

/// The number of a call, and its answer as `{ "Ok" }` or `{ "Err" }`.
pub(crate) type Answered = (u32, Result<Answer, PlatformError>);

/// What the runtime did with one input, as JSON for the test kit.
#[derive(Default, Serialize)]
pub(crate) struct Done {
    /// Each desktop agent message, with the instance it goes to, in order.
    pub(crate) messages: Vec<Delivery>,
    /// What happened to windows, with the instances that may hear of it, in order.
    pub(crate) events: Vec<Happened>,
    /// The app and module instances to start.
    pub(crate) launches: Vec<Started>,
    /// The module instances whose pages start again, as the runtime loaded their windows again.
    pub(crate) reloads: Vec<String>,
    pub(crate) answers: Vec<Answered>,
    /// The title and body of each notification the operating system showed, in order.
    pub(crate) notifications: Vec<(String, String)>,
}

#[derive(Serialize)]
pub(crate) struct Delivery {
    pub(crate) to: String,
    pub(crate) message: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Started {
    pub(crate) instance_id: String,
    pub(crate) app_id: String,
    /// Whether it is a module's window.
    pub(crate) module: bool,
}

#[derive(Serialize)]
pub(crate) struct Happened {
    pub(crate) to: Vec<String>,
    pub(crate) event: Value,
}

impl From<(Value, Vec<InstanceId>)> for Happened {
    fn from((event, audience): (Value, Vec<InstanceId>)) -> Self {
        let to = audience.iter().map(ToString::to_string).collect();
        Self { to, event }
    }
}
