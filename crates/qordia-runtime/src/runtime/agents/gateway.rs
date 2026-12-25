//! The gateway (ADR 0026): how an agent asks models and MCP servers outside the desk. The rules of
//! `qordia-agents` say where a request may go and what it asks for there. A server's tool is used as
//! any other: with the user's approval if it needs that, and with a record.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use qordia_agents::{Act, Method, Outside, OutsideRequest, Permit, Refusal};
use qordia_audit::{Caller as Audited, Event};
use qordia_core::{Limit, json_length, lock};
use qordia_manifest::Endpoint;
use qordia_permissions::Command;
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use super::Asker;
use super::approving::{Held, Next};
use super::exchanges::{About, Call};
use super::uses::Use;
use crate::error::{RuntimeError, to_platform_error};
use crate::outbound::OutboundId;
use crate::runtime::Runtime;
use crate::runtime::answers::Reply;
use crate::runtime::calls::read;

/// The arguments of `gateway_write`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Write {
    call_id: String,
    body: String,
}

/// The arguments of `gateway_send`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Send {
    call_id: String,
    method: Method,
    url: Url,
    headers: BTreeMap<String, String>,
    /// The body, or the rest of one that `gateway_write` began.
    body: String,
}

/// The arguments of `gateway_read`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    call_id: String,
}

/// A request that may go out, once the user approves of the tool that it uses if that needs it.
pub(super) struct Outgoing {
    pub(super) call: Call,
    /// The visit of the instance that it is part of.
    pub(super) visit: u64,
    pub(super) endpoint: Endpoint,
    pub(super) request: OutsideRequest,
}

impl Asker<'_> {
    /// Its request with the id `id`.
    fn call(self, id: String) -> Call {
        Call {
            agent: self.app.id.clone(),
            instance: self.me.clone(),
            id,
        }
    }
}

impl Runtime {
    /// `gateway_write`: `by` gives the next part of the body of a request that it sends later.
    pub(super) fn gateway_write(&self, by: Asker<'_>, args: &Value) -> Result<(), RuntimeError> {
        let Write { call_id, body } = read(args)?;
        let part = decoded(&body)?;
        let now = self.ports.clock.now();
        let mut work = lock(&self.agents);
        work.joined_visit(by.me)?;
        work.exchanges.write(by.call(call_id), &part, now)
    }

    /// `gateway_send`: sends a request of `by`. The answer comes once the server's reply begins.
    pub(super) fn gateway_send(&self, by: Asker<'_>, args: &Value, reply: Reply) {
        let (outgoing, asks) = match self.outgoing(by, args) {
            Ok(outgoing) => outgoing,
            Err(error) => return reply(Err(to_platform_error(&error))),
        };
        let (tool, name, arguments) = match asks {
            Outside::Model(name) => {
                let about = About::Model(name, Box::default());
                return self.send_now(outgoing, about, reply);
            }
            Outside::Protocol => return self.send_now(outgoing, About::Protocol, reply),
            Outside::Tool(tool, name, arguments) => (tool, name, arguments),
        };
        let admitted = self.admit(by, tool, json_length(&arguments), None, reply);
        let Some((mut used, permit, reply)) = admitted else {
            return;
        };
        used.call = Some(outgoing.call.id.clone());
        let used = Box::new(used);
        let Permit::Ask { lasting } = permit else {
            return self.send_now(outgoing, About::Tool(used), reply);
        };
        let wish = used.wish(Act::Outside {
            endpoint: outgoing.endpoint.id.clone(),
            tool: name,
        });
        // Before the user is asked, so that they allow nothing there is no room for, and it ends as any
        // other.
        if let Some(id) = self.open(outgoing, About::Tool(used.clone()), reply) {
            self.ask_user(Held::Use(used, Next::Outside(id, arguments)), wish, lasting);
        }
    }

    /// Sends `outgoing`, which needs nobody's approval.
    fn send_now(&self, outgoing: Outgoing, about: About, reply: Reply) {
        if let Some(id) = self.open(outgoing, about, reply) {
            self.send_out(id);
        }
    }

    /// The request in `args`, as it may go out for `by`, and what it asks for.
    fn outgoing<'a>(
        &self,
        by: Asker<'a>,
        args: &Value,
    ) -> Result<(Outgoing, Outside<'a>), RuntimeError> {
        let Send {
            call_id,
            method,
            url,
            headers,
            body,
        } = read(args)?;
        let call = by.call(call_id);
        let mut work = lock(&self.agents);
        let mut whole = work.exchanges.written(&call);
        let visit = work.joined_visit(by.me)?;
        let counted = work.request(&call.agent, self.ports.clock.now());
        drop(work);
        let origin = url.origin().ascii_serialization();
        let refused = |refusal| self.refuse_outside(by, &origin, refusal);
        counted.map_err(refused)?;
        self.viewer()?;
        whole.append(&mut decoded(&body)?);
        let mut request = OutsideRequest {
            method,
            url,
            headers,
            body: whole,
        };
        let (endpoint, asks) = by.grant.outside(&mut request).map_err(refused)?;
        let outgoing = Outgoing {
            call,
            visit,
            endpoint: endpoint.clone(),
            request,
        };
        Ok((outgoing, asks))
    }

    /// Records that `by` may not make a request to `origin`: no record has more of a URL.
    fn refuse_outside(&self, by: Asker<'_>, origin: &str, refusal: Refusal) -> RuntimeError {
        self.ports.audit.record(&Event::PermissionDenied {
            caller: Audited::App(&by.app.id, by.me),
            command: Command::GatewaySend.name(),
            needs: None,
            reason: &format!("{refusal}: {origin}"),
        });
        refusal.into()
    }

    /// Sends the request of the exchange `id`, which `used` a tool that the user allows, unless its agent
    /// has left or may not use the tool any more.
    pub(super) fn outside_allowed(&self, used: &Use, id: OutboundId) {
        let admitted = self.admitted();
        if self.still(&used.instance, &used.tool, &admitted).is_none() {
            let left = to_platform_error(&RuntimeError::AgentLeft);
            return self.end_exchange(id, Err(left));
        }
        self.send_out(id);
    }

    /// `gateway_read`: answers `by` with what has come of a reply since it last asked, once there is
    /// anything, or with `null` at its end.
    pub(super) fn gateway_read(&self, by: Asker<'_>, args: &Value, reply: Reply) {
        let call = match read(args) {
            Ok(Read { call_id }) => by.call(call_id),
            Err(error) => return reply(Err(to_platform_error(&error))),
        };
        let waits = lock(&self.agents).exchanges.wait(&call, reply);
        match waits {
            Ok(id) => self.ports.outbound.more(id),
            Err(reply) => reply(Err(to_platform_error(&RuntimeError::NothingToRead))),
        }
    }
}

/// The bytes that a call carries as Base64 in `body`.
fn decoded(body: &str) -> Result<Vec<u8>, RuntimeError> {
    let bytes = STANDARD.decode(body);
    let bytes = bytes.map_err(|_| RuntimeError::BadCall("`body` is not Base64".to_owned()))?;
    Limit::GatewayPartBytes.check(bytes.len())?;
    Ok(bytes)
}
