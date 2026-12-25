//! What an agent may ask of the models and MCP servers outside the desk.

use qordia_core::Limit;
use qordia_manifest::{Endpoint, EndpointKind, endpoint_tool};

use super::{Asked, Grant};
use crate::gateway::{Outside, OutsideRequest, model, passed_on, read_mcp, sign_out};
use crate::refusal::Refusal;

impl Grant {
    /// The endpoint that `request` is for, and what it asks for there. The request keeps only the
    /// headers that go on, and nothing in its URL that signs in.
    ///
    /// # Errors
    ///
    /// A [`Refusal`] if the agent may call nothing at its URL, or if it asks an MCP server for anything
    /// but the tools that the desk's manifest lists, or in a way that the server could read as another
    /// request.
    pub fn outside(
        &self,
        request: &mut OutsideRequest,
    ) -> Result<(&Endpoint, Outside<'_>), Refusal> {
        if self.stopped {
            return Err(Refusal::Stopped);
        }
        let endpoint = self.catalogue.endpoint(&request.url);
        let endpoint = endpoint.filter(|it| self.endpoints.contains(&it.id));
        let endpoint = endpoint.ok_or(Refusal::NoEndpoint)?;
        let kind = endpoint.kind;
        request.headers.retain(|name, _| passed_on(kind, name));
        sign_out(&mut request.url);
        let most = match kind {
            EndpointKind::Model => Limit::ModelRequestBytes,
            EndpointKind::Mcp => Limit::McpRequestBytes,
        };
        let fits = most.check(request.body.len());
        fits.map_err(|_| Refusal::TooLarge(most))?;
        if kind == EndpointKind::Model {
            return Ok((endpoint, Outside::Model(model(&request.body))));
        }
        let Some((name, arguments)) = read_mcp(request)? else {
            return Ok((endpoint, Outside::Protocol));
        };
        match self.named(&endpoint_tool(&endpoint.id, &name)) {
            Asked::Tool(tool) => Ok((endpoint, Outside::Tool(tool, name, arguments))),
            Asked::Own | Asked::Never => Err(Refusal::NotForAgents),
        }
    }
}
