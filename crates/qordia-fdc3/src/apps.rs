//! Requests about apps and the agent itself: opening apps, finding their instances, and
//! describing them.

use std::ops::ControlFlow::{self, Break, Continue};

use qordia_core::InstanceId;
use qordia_types::fdc3::{
    AgentResponse, AppIdentifier, AppMetadata, AppRequest, AppRequestMeta, CloseError,
    CloseErrorResponsePayload, FindInstancesResponsePayload, FindInstancesSuccessResponsePayload,
    GetAppMetadataErrorResponsePayload, GetAppMetadataResponsePayload,
    GetAppMetadataSuccessResponsePayload, GetInfoResponsePayload, GetInfoSuccessResponsePayload,
    ImplementationMetadata, ImplementationMetadataOptionalFeatures, OpenError, OpenRequestPayload,
    ResolveError,
};

use crate::agent::Agent;
use crate::connection::Connection;
use crate::judge::Given;
use crate::outbox::Close;
use crate::turn::Turn;
use crate::waiting::{Asker, Awaits};

impl Agent {
    /// Answers a request about apps, or gives the request back. `None` means the answer
    /// comes later.
    pub(crate) fn apps_request(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: AppRequest,
    ) -> ControlFlow<Option<AgentResponse>, AppRequest> {
        Break(Some(match request {
            AppRequest::FindInstancesRequest { meta, payload } => {
                AgentResponse::FindInstancesResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: self.instances(&payload.app.app_id),
                }
            }
            AppRequest::GetAppMetadataRequest { meta, payload } => {
                AgentResponse::GetAppMetadataResponse {
                    meta: self.reply(turn, from, &meta),
                    payload: self.app_metadata(&payload.app),
                }
            }
            AppRequest::OpenRequest { meta, payload } => {
                if let Err(error) = self.open(turn, from, &meta, payload) {
                    self.answer_open(turn, from, &meta, Err(error));
                }
                return Break(None);
            }
            // Closing the window ends the page, so only a failure has an answer.
            AppRequest::CloseRequest { meta, .. } => {
                turn.close(from.clone(), meta);
                return Break(None);
            }
            other => return Continue(other),
        }))
    }

    /// Tells the app that asked for its window to close that it stays open.
    pub(crate) fn close_failed(&self, turn: &mut Turn<'_>, close: &Close) {
        let error = CloseError::ErrorOnClose;
        let payload = CloseErrorResponsePayload { error }.into();
        let response = |meta| AgentResponse::CloseResponse { meta, payload };
        self.answer_later(turn, &close.instance, &close.request, response);
    }

    /// `findInstances`: the connected instances of `app_id`, none for an app the desk lacks.
    fn instances(&self, app_id: &str) -> FindInstancesResponsePayload {
        let metadata = self.connections.values().map(|c| &c.metadata);
        let listing = self.directory.find(app_id);
        let of_app = metadata.filter(|m| listing.is_some_and(|app| app.id.as_str() == m.app_id));
        let app_identifiers = of_app.cloned().collect();
        FindInstancesSuccessResponsePayload { app_identifiers }.into()
    }

    /// `getAppMetadata`: an app, or one of its connected instances.
    fn app_metadata(&self, app: &AppIdentifier) -> GetAppMetadataResponsePayload {
        match self.describe(app) {
            Ok(app_metadata) => GetAppMetadataSuccessResponsePayload { app_metadata }.into(),
            Err(error) => GetAppMetadataErrorResponsePayload {
                error: error.into(),
            }
            .into(),
        }
    }

    fn describe(&self, app: &AppIdentifier) -> Result<AppMetadata, ResolveError> {
        let listing = self.directory.find(&app.app_id);
        let listing = listing.ok_or(ResolveError::TargetAppUnavailable)?;
        let Some(instance) = &app.instance_id else {
            return Ok(listing.metadata.clone());
        };
        let (_, connection) = self.instance_of(instance, listing)?;
        Ok(connection.metadata.clone())
    }

    /// `open`: launches a new instance of the app, which may not be a module, or finds the one of an
    /// app that runs once at a time. It is answered once the instance connects and, when there is a
    /// context, once the instance listens for it. An app that may not have a context from another is
    /// not opened with one.
    fn open(
        &mut self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: &AppRequestMeta,
        payload: OpenRequestPayload,
    ) -> Result<(), OpenError> {
        let found = self.directory.find(&payload.app.app_id);
        let found = found.filter(|listing| listing.launchable);
        let app = found.ok_or(OpenError::AppNotFound)?.id.clone();
        let said = payload.metadata;
        let context = payload.context;
        let delivery = context.map(|context| self.delivery(turn, from, context, said));
        let delivery = delivery.transpose();
        let delivery = delivery.map_err(|_| OpenError::MalformedContext)?;
        if delivery.is_some() && !turn.judge().gives(app.as_str(), Given::Opening) {
            return Err(OpenError::ResolverUnavailable);
        }
        let context_type = delivery.as_ref().map(|it| it.context_type.as_str());
        let listens = |c: &Connection| context_type.is_none_or(|it| c.listens_anywhere(it));
        let only = self.only_instance(app.as_str(), listens);
        if !self.room_to_wait(only.is_none()) {
            return Err(OpenError::ErrorOnLaunch);
        }
        let launch = || turn.launch(app.clone(), from, delivery.as_ref());
        let instance = only.unwrap_or_else(launch);
        let asker = Asker {
            from: from.clone(),
            request: request.clone(),
            gone: false,
        };
        self.wait(turn, asker, instance, app, Awaits::Open(delivery));
        Ok(())
    }
}

/// `getInfo`: who the agent is, what it supports, and who is asking (`caller`).
pub(crate) fn info(caller: &AppMetadata) -> GetInfoResponsePayload {
    GetInfoSuccessResponsePayload {
        implementation_metadata: implementation(caller),
    }
    .into()
}

/// Who the agent is and what it supports, as `caller` is told.
pub(crate) fn implementation(caller: &AppMetadata) -> ImplementationMetadata {
    ImplementationMetadata {
        app_metadata: caller.clone(),
        fdc3_version: "3.0".to_owned(),
        optional_features: ImplementationMetadataOptionalFeatures {
            desktop_agent_bridging: false,
            user_channel_membership_ap_is: true,
        },
        provider: "Qordia".to_owned(),
        provider_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
    }
}
