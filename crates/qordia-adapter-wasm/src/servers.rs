//! The models and MCP servers outside a test desk, which the test answers for.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use qordia_auth::agent_entry;
use qordia_auth::fakes::MemorySecrets;
use qordia_auth::{ExposeSecret as _, SecretStore as _};
use qordia_core::Timestamp;
use qordia_manifest::{EndpointAuth, Manifest};
use qordia_runtime::fakes::Wanted;
use qordia_runtime::{OutboundError, OutboundId, OutboundReport, Reported};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::Desk;

/// The user's keys for the endpoints of `manifest` that want one, each of them `test`.
pub(crate) fn keys(manifest: &Manifest) -> Result<Arc<MemorySecrets>, String> {
    let keys = MemorySecrets::default();
    for endpoint in manifest.endpoints() {
        if matches!(endpoint.auth, EndpointAuth::Key(_)) {
            let entry = agent_entry(manifest.desk_id(), &endpoint.url);
            let kept = keys.save(&entry, &"test".to_owned().into());
            kept.map_err(|e| e.to_string())?;
        }
    }
    Ok(Arc::new(keys))
}

/// What the runtime asks of a server, for the test kit, which has a request signed in as the server
/// gets it.
pub(crate) fn outward(wanted: Wanted) -> Value {
    match wanted {
        Wanted::Sent(id, mut request, credential) => {
            if let Some((header, value)) = credential {
                let value = value.expose_secret().to_owned();
                request.headers.insert(header, value);
            }
            json!({
                "type": "send",
                "id": id.0,
                "method": request.method,
                "url": request.url,
                "headers": request.headers,
                "body": STANDARD.encode(request.body),
            })
        }
        Wanted::More(id) => json!({ "type": "more", "id": id.0 }),
        Wanted::Ended(id) => json!({ "type": "end", "id": id.0 }),
    }
}

/// What the test kit says came of a request.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Came {
    Began(u16, Vec<(String, String)>),
    /// As Base64.
    Part(String),
    /// With why, if it broke off.
    Over(Option<String>),
}

#[wasm_bindgen]
impl Desk {
    /// Takes what `came`, as JSON, of the request `id` to a server outside the desk, at `now`. Returns
    /// what the runtime did, as JSON.
    ///
    /// # Errors
    ///
    /// When `came` is malformed.
    pub fn outside(&self, id: u32, came: &str, now: u64) -> Result<String, String> {
        let what = match serde_json::from_str(came).map_err(|e| e.to_string())? {
            Came::Began(status, headers) => Reported::Began(status, headers),
            Came::Part(part) => Reported::Part(STANDARD.decode(part).map_err(|e| e.to_string())?),
            Came::Over(None) => Reported::Over(Ok(())),
            Came::Over(Some(why)) => Reported::Over(Err(OutboundError::Failed(why))),
        };
        self.clock.set(Timestamp::from_millis(now));
        let id = OutboundId(id.into());
        self.runtime.on_outbound_report(OutboundReport { id, what });
        self.done()
    }
}
