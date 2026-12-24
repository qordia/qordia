//! The user of a test desk, who approves what agents do as the test says.

use qordia_core::{ApprovalId, Timestamp};
use qordia_types::audit_event_v1::ApprovalAnswer;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::Desk;

#[wasm_bindgen]
impl Desk {
    /// The user gives `answer` to the approval `id` at `now`: `allowOnce`, `allowUntilSignOut` or
    /// `deny`. Returns what the runtime did, as JSON.
    ///
    /// # Errors
    ///
    /// When the id is malformed, or `answer` is none of these.
    pub fn answer(&self, id: &str, answer: &str, now: u64) -> Result<String, String> {
        let id = ApprovalId::parse(id).map_err(|e| e.to_string())?;
        let answer = match answer {
            "allowOnce" => ApprovalAnswer::AllowedOnce,
            "allowUntilSignOut" => ApprovalAnswer::AllowedUntilSignOut,
            "deny" => ApprovalAnswer::Denied,
            _ => return Err(format!("`{answer}` is no answer to an approval")),
        };
        self.clock.set(Timestamp::from_millis(now));
        self.runtime.answer_approval(&id, answer);
        self.done()
    }
}
