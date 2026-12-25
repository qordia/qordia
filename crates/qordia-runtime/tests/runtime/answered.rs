//! What a call to the desk came to.

use std::sync::{Arc, Mutex};

use qordia_types::{ErrorCode, PlatformError};
use serde_json::Value;

/// The answer to a call, once there is one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Answered(Arc<Mutex<Option<Result<Value, PlatformError>>>>);

impl Answered {
    pub(crate) fn set(&self, answer: Result<Value, PlatformError>) {
        *self.0.lock().unwrap() = Some(answer);
    }

    pub(crate) fn is_waiting(&self) -> bool {
        self.0.lock().unwrap().is_none()
    }

    pub(crate) fn ok(&self) -> Value {
        let answer = self.0.lock().unwrap().clone();
        answer.expect("an answer").expect("no error")
    }

    pub(crate) fn error(&self) -> (ErrorCode, String) {
        let error = self.refusal();
        (error.code, error.message)
    }

    pub(crate) fn refusal(&self) -> PlatformError {
        let answer = self.0.lock().unwrap().clone();
        answer.expect("an answer").expect_err("an error")
    }
}
