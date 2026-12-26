//! What an agent's requests to the models and MCP servers outside the desk ask for, as far as the desk
//! reads them, and which of their headers go on. It reads no reply but for a model's token counts, and
//! for whether an MCP server has answered.

mod headers;
mod mcp;
mod reply;

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_manifest::is_plain;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;

pub use self::headers::passed_back;
pub(crate) use self::headers::{passed_on, sign_out};
pub(crate) use self::mcp::read as read_mcp;
pub use self::reply::ReplyReader;
use crate::catalogue::Tool;

/// How long an agent may leave the reply to a request unread, or a body that it writes in parts
/// unfinished. After that, the desk gives up on it.
pub const UNREAD_WAIT: Duration = Duration::from_secs(600);

/// The HTTP methods an agent may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    /// GET.
    Get,
    /// POST.
    Post,
    /// DELETE.
    Delete,
}

/// A request of an agent's to a model or an MCP server.
#[derive(Clone, Debug)]
pub struct OutsideRequest {
    /// Its method.
    pub method: Method,
    /// Where it goes.
    pub url: Url,
    /// Its headers, by their names in lower case.
    pub headers: BTreeMap<String, String>,
    /// Its body.
    pub body: Vec<u8>,
}

/// What an [`OutsideRequest`] asks for.
#[derive(Debug)]
pub enum Outside<'a> {
    /// Anything of a model, by this name if the request gives one.
    Model(Option<String>),
    /// A use of this tool of an MCP server, by the server's name for it, with these arguments.
    Tool(&'a Tool, String, Map<String, Value>),
    /// What an MCP client and server do to work together at all.
    Protocol,
}

/// The model that the request `body` names, if it is a name that a record can hold.
pub(crate) fn model(body: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct Named {
        model: String,
    }
    let Named { model } = serde_json::from_slice(body).ok()?;
    is_plain(&model, b"-_.:/@+", Limit::ModelNameLength).then_some(model)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_model_is_recorded_by_a_name_and_nothing_else() {
        let named = |body: Value| model(body.to_string().as_bytes());
        for name in ["claude-opus-5-6", "meta/llama-4@latest", "gpt-oss:20b"] {
            let body = json!({ "messages": [{ "model": "x" }], "model": name });
            assert_eq!(named(body).as_deref(), Some(name));
        }
        let max = Limit::ModelNameLength.max();
        assert!(named(json!({ "model": "m".repeat(max) })).is_some());
        for refused in [
            json!({ "model": "m".repeat(max + 1) }),
            json!({ "model": "sell all of it" }),
            json!({ "model": "" }),
            json!({ "model": ["x"] }),
            json!({}),
            json!("model"),
        ] {
            assert_eq!(named(refused.clone()), None, "{refused}");
        }
    }
}
