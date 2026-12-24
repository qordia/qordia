//! What the bridge asks of the desk: the runtime's use cases for programs on the bridge, behind a
//! trait so the server can be tested without a desk.

use qordia_core::{AppId, ErrorCode, InstanceId};
use qordia_permissions::Command;
use qordia_runtime::{Caller, Joining, Reply, Runtime, to_platform_error};
use qordia_types::PlatformError;
use qordia_types::fdc3::AppMetadata;
use serde_json::Value;

/// Where the bridge routes a new instance's messages, before anything is sent to it.
pub type Attach<'a> = Box<dyn FnOnce(&InstanceId) + 'a>;

/// The desk a bridge serves.
pub trait Desk: Send + Sync {
    /// A program joins as an instance of `app`, as `joining` says; `attach` runs with the instance before anything is
    /// sent to it. Returns the instance and its metadata.
    ///
    /// # Errors
    ///
    /// Why the desk refused it, which the desk has recorded. `attach` may have run.
    fn join(
        &self,
        app: &AppId,
        joining: Joining<'_>,
        attach: Attach<'_>,
    ) -> Result<(InstanceId, AppMetadata), PlatformError>;
    /// The bridge refused a program before it said which app it is.
    fn refused(&self, code: ErrorCode, reason: &str);
    /// An FDC3 message from the program `instance`.
    fn post(&self, instance: &InstanceId, json: &str);
    /// A call the program `instance` makes, which `reply` answers.
    fn call(&self, instance: &InstanceId, command: Command, args: &Value, reply: Reply);
    /// The connection of the program `instance` has ended.
    fn left(&self, instance: &InstanceId);
}

impl Desk for Runtime {
    fn join(
        &self,
        app: &AppId,
        joining: Joining<'_>,
        attach: Attach<'_>,
    ) -> Result<(InstanceId, AppMetadata), PlatformError> {
        self.bridge_join(app, joining, attach)
            .map_err(|error| to_platform_error(&error))
    }

    fn refused(&self, code: ErrorCode, reason: &str) {
        self.bridge_refused(None, code, reason);
    }

    fn post(&self, instance: &InstanceId, json: &str) {
        // As from a page, nothing goes back for a message the agent cannot take.
        if let Err(error) = self.bridge_post(instance, json) {
            tracing::debug!(%error, %instance, "the desk did not take a program's FDC3 message");
        }
    }

    fn call(&self, instance: &InstanceId, command: Command, args: &Value, reply: Reply) {
        Runtime::call(
            self,
            &Caller::Bridge(instance.clone()),
            command,
            args,
            reply,
        );
    }

    fn left(&self, instance: &InstanceId) {
        self.bridge_left(instance);
    }
}
