//! What the desk's agents have under way with models and MCP servers.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use qordia_agents::{OutsideRequest, ReplyReader, UNREAD_WAIT};
use qordia_core::{AppId, InstanceId, Limit, Timestamp};
use qordia_manifest::Endpoint;
use qordia_types::PlatformError;

use super::uses::Use;
use crate::error::RuntimeError;
use crate::outbound::OutboundId;
use crate::runtime::answers::{Answer, Reply};

/// Names a request of an agent's instance, by the id that this gave it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Call {
    pub(super) agent: AppId,
    pub(super) instance: InstanceId,
    pub(super) id: String,
}

/// The tokens that came for exchanges, or why none did. The broker answers while it is held, so these
/// wait here until it is free.
pub(in crate::runtime) type Tokens = Arc<Mutex<Vec<(OutboundId, Result<Answer, PlatformError>)>>>;

/// What the desk's agents have under way with models and MCP servers.
#[derive(Default)]
pub(super) struct Exchanges {
    /// The bodies that agents write in parts before they send them, and when each last grew.
    bodies: BTreeMap<Call, (Vec<u8>, Timestamp)>,
    open: BTreeMap<OutboundId, Exchange>,
    /// How many exchanges there were.
    count: u64,
}

/// A request to a model or an MCP server, and its reply.
pub(in crate::runtime) struct Exchange {
    pub(super) call: Call,
    pub(super) endpoint: Endpoint,
    pub(super) about: About,
    pub(super) since: Timestamp,
    /// The request, until the user allows it if they are asked, and the desk has what signs in there.
    pub(super) unsent: Option<OutsideRequest>,
    /// The agent's call that waits for the reply to begin, or for more of it.
    pub(super) waits: Option<Reply>,
    /// When something last came of it.
    pub(super) heard: Timestamp,
    /// The status of the reply, once that has begun.
    pub(super) status: Option<u16>,
    /// How many bytes of the reply came.
    pub(super) bytes: usize,
    /// What the desk has read of them, for the record.
    pub(super) reply: ReplyReader,
}

/// What a request is about, for its record.
pub(super) enum About {
    /// A model, by its name if the request gives one.
    Model(Option<String>),
    /// A use of an MCP server's tool.
    Tool(Box<Use>),
    /// What an MCP client and server do to work together at all, which has no record.
    Protocol,
}

impl Exchanges {
    /// Adds `part` to the body that `call` sends later, at `now`.
    pub(super) fn write(
        &mut self,
        call: Call,
        part: &[u8],
        now: Timestamp,
    ) -> Result<(), RuntimeError> {
        Limit::GatewayHeldBytes.check(self.held() + part.len())?;
        if !self.bodies.contains_key(&call) {
            let theirs = self.bodies.keys().filter(|it| it.agent == call.agent);
            Limit::GatewayStreamsPerAgent.check(theirs.count() + 1)?;
        }
        let (body, grew) = self.bodies.entry(call).or_insert_with(|| (Vec::new(), now));
        Limit::ModelRequestBytes.check(body.len() + part.len())?;
        body.extend_from_slice(part);
        *grew = now;
        Ok(())
    }

    /// Takes what was written for `call`.
    pub(super) fn written(&mut self, call: &Call) -> Vec<u8> {
        let written = self.bodies.remove(call);
        written.map(|(body, _)| body).unwrap_or_default()
    }

    /// How many bytes wait here to be sent.
    fn held(&self) -> usize {
        let bodies = self.bodies.values().map(|(body, _)| body.len());
        let unsent = self.open.values().filter_map(|it| it.unsent.as_ref());
        bodies.chain(unsent.map(|it| it.body.len())).sum()
    }

    /// Whether there is room for one more exchange, which `call` begins.
    pub(super) fn check_room(&self, call: &Call) -> Result<(), RuntimeError> {
        let theirs = self.open.values().map(|it| &it.call);
        if theirs.clone().any(|other| other == call) {
            let error = "`callId` is that of another request, which is still open";
            return Err(RuntimeError::BadCall(error.to_owned()));
        }
        let theirs = theirs.filter(|it| it.agent == call.agent);
        Limit::GatewayStreamsPerAgent.check(theirs.count() + 1)?;
        Ok(Limit::GatewayStreams.check(self.open.len() + 1)?)
    }

    pub(super) fn open(&mut self, exchange: Exchange) -> OutboundId {
        self.count += 1;
        let id = OutboundId(self.count);
        self.open.insert(id, exchange);
        id
    }

    /// Has `reply` wait for more of the reply to `call`. Gives it back if there is none to read, or
    /// another waits.
    pub(super) fn wait(&mut self, call: &Call, reply: Reply) -> Result<OutboundId, Reply> {
        let readable = self
            .open
            .iter_mut()
            .find(|(_, it)| it.call == *call && it.status.is_some() && it.waits.is_none());
        let Some((id, exchange)) = readable else {
            return Err(reply);
        };
        exchange.waits = Some(reply);
        Ok(*id)
    }

    pub(super) fn get(&mut self, id: OutboundId) -> Option<&mut Exchange> {
        self.open.get_mut(&id)
    }

    pub(super) fn take(&mut self, id: OutboundId) -> Option<Exchange> {
        self.open.remove(&id)
    }

    /// Takes the exchanges of the calls that `picks` accepts, and drops what was written for others.
    pub(super) fn take_those(
        &mut self,
        picks: impl Fn(&Call) -> bool,
    ) -> Vec<(OutboundId, Exchange)> {
        self.bodies.retain(|call, _| !picks(call));
        let picked = self.open.extract_if(.., |_, it| picks(&it.call));
        picked.collect()
    }

    /// Takes the exchanges whose agent has read nothing for [`UNREAD_WAIT`] at `now`, and drops the
    /// bodies that it has not gone on with for as long.
    pub(super) fn take_unread(&mut self, now: Timestamp) -> Vec<(OutboundId, Exchange)> {
        let is_over = |since| now.saturating_since(since) >= UNREAD_WAIT;
        self.bodies.retain(|_, (_, grew)| !is_over(*grew));
        let unread = |_: &OutboundId, it: &mut Exchange| it.waits.is_none() && is_over(it.heard);
        self.open.extract_if(.., unread).collect()
    }
}
