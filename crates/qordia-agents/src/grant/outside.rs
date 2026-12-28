//! What an agent may ask of the models and MCP servers outside the desk.

use qordia_core::Limit;
use qordia_manifest::{Endpoint, EndpointKind, endpoint_tool};
use qordia_types::GatewayEndpoint;

use super::{Asked, Grant};
use crate::gateway::{Outside, OutsideRequest, model, passed_on, read_mcp, sign_out};
use crate::refusal::Refusal;

impl Grant {
    /// The endpoints that it may call now, each with the tools there that it may use.
    #[must_use]
    pub fn endpoints(&self) -> Vec<GatewayEndpoint> {
        if self.stopped {
            return Vec::new();
        }
        let listed = self.listed().map(|it| GatewayEndpoint {
            id: it.id.clone(),
            kind: it.kind,
            url: it.url.to_string(),
            model: it.model.clone(),
            tools: self.tools_at(it),
        });
        listed.collect()
    }

    /// The endpoints that its section lists, but for those that the desk keeps it from.
    fn listed(&self) -> impl Iterator<Item = &Endpoint> {
        let all = self.catalogue.endpoints().iter();
        all.filter(|it| self.endpoints.contains(&it.id))
    }

    /// The tools of `endpoint` that it may use, by the server's names.
    fn tools_at(&self, endpoint: &Endpoint) -> Vec<String> {
        let names = endpoint.tools.keys();
        names
            .filter(|name| self.usable(&endpoint_tool(&endpoint.id, name)).is_some())
            .cloned()
            .collect()
    }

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
        let endpoint = self.listed().find(|it| it.covers(&request.url));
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
