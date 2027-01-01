//! What each thing that an agent asks for would do, as the person at the desk is asked about it.

use qordia_fdc3::Handler;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::ArrangeWindowsAction;
use qordia_types::fdc3::{AddContextListenerRequestPayload, AppRequest};
use serde_json::{Map, Value};

use super::Grant;
use crate::act::{Act, context_of};
use crate::native::NativeUse;
use crate::refusal::Refusal;

impl Grant {
    /// What the platform command `command` with `args` would do.
    ///
    /// # Errors
    ///
    /// [`Refusal::NeedsApproval`] for one that is no tool's, as nobody could tell the person what it
    /// does.
    pub fn act_of_command(&self, command: Command, args: &Value) -> Result<Act, Refusal> {
        let given = |field| {
            // One that is not there names nothing.
            let given = args.get(field).and_then(Value::as_str);
            given.unwrap_or_default().to_owned()
        };
        let arrange = |how| Act::Arrange {
            how,
            window: given("instanceId"),
        };
        Ok(match command {
            Command::ListApps => Act::FindApps,
            Command::ListWindows => Act::ListWindows,
            Command::LaunchApp => self.act_of_opening(given("appId"), None)?,
            Command::MoveWindow => arrange(ArrangeWindowsAction::Move),
            Command::ResizeWindow => arrange(ArrangeWindowsAction::Resize),
            Command::FocusWindow => arrange(ArrangeWindowsAction::Focus),
            Command::CloseWindow => arrange(ArrangeWindowsAction::Close),
            Command::SaveWorkspace => Act::Save(given("name")),
            Command::RestoreWorkspace => Act::Restore(given("name")),
            Command::CreateNotification => Act::Notify,
            _ => return Err(Refusal::NeedsApproval),
        })
    }

    /// What `request` would do, whose intent, if it raises one, goes `to` there.
    ///
    /// # Errors
    ///
    /// [`Refusal::NeedsApproval`] for one that is no tool's, and [`Refusal::Unfilled`] and
    /// [`Refusal::NotShown`] for one whose context a native app cannot start with.
    pub fn act_of_request(
        &self,
        request: &AppRequest,
        to: Option<Handler<'_>>,
    ) -> Result<Act, Refusal> {
        let context = context_of(request).map(|(context, _)| context);
        Ok(match request {
            AppRequest::FindInstancesRequest { .. }
            | AppRequest::FindIntentRequest { .. }
            | AppRequest::FindIntentsByContextRequest { .. }
            | AppRequest::GetAppMetadataRequest { .. } => Act::FindApps,
            AppRequest::GetCurrentContextRequest { payload, .. } => {
                Act::Read(payload.channel_id.clone())
            }
            AppRequest::AddContextListenerRequest { payload, .. } => {
                let (AddContextListenerRequestPayload::Variant0 { channel_id, .. }
                | AddContextListenerRequestPayload::Variant1 { channel_id, .. }) = payload;
                Act::Listen(channel_id.clone())
            }
            AppRequest::AddEventListenerRequest { payload, .. } => {
                Act::Listen(payload.channel_id.clone())
            }
            AppRequest::BroadcastRequest { payload, .. } => Act::Share(payload.channel_id.clone()),
            AppRequest::ClearContextRequest { payload, .. } => {
                Act::Clear(payload.channel_id.clone())
            }
            AppRequest::OpenRequest { payload, .. } => {
                self.act_of_opening(payload.app.app_id.clone(), context)?
            }
            AppRequest::RaiseIntentRequest { .. }
            | AppRequest::RaiseIntentForContextRequest { .. } => match to {
                Some(Handler { app, intent, .. }) => Act::Raise {
                    app: app.clone(),
                    intent: intent.to_owned(),
                    native: self.native_use(app.as_str(), context)?,
                },
                // The answer says which apps handle it.
                None => Act::FindApps,
            },
            _ => return Err(Refusal::NeedsApproval),
        })
    }

    fn act_of_opening(
        &self,
        app: String,
        context: Option<&Map<String, Value>>,
    ) -> Result<Act, Refusal> {
        let native = self.native_use(&app, context)?;
        Ok(Act::Open { app, native })
    }

    /// The use of the program of `app` with `context`, if that is a native app.
    fn native_use(
        &self,
        app: &str,
        context: Option<&Map<String, Value>>,
    ) -> Result<Option<NativeUse>, Refusal> {
        let native = self.catalogue.native(app);
        let used = native.map(|native| NativeUse::of(native, context));
        used.transpose()
    }
}
