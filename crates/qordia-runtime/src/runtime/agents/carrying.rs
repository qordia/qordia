//! Carries what agents ask outside the desk: signs each request in, passes the reply on as the agent
//! reads it, and records how it ended.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use qordia_agents::{Refusal, ReplyReader, passed_back};
use qordia_audit::{AgentEvent, Caller, Event, Failure, ModelUse, Reached, ToolUse};
use qordia_auth::{ExposeSecret as _, agent_entry, authorization, desk_scopes};
use qordia_core::{ErrorCode, Limit, lock};
use qordia_manifest::{Endpoint, EndpointAuth, KeyHeader};
use qordia_types::{GatewayReply, PlatformError};

use super::exchanges::{About, Call, Exchange};
use super::gateway::Outgoing;
use super::uses::failure;
use crate::error::{RuntimeError, to_platform_error};
use crate::outbound::{Credential, OutboundId, OutboundReport, Reported};
use crate::runtime::Runtime;
use crate::runtime::answers::{Answer, Reply};

/// The header that a token goes in, and a key whose endpoint names no other.
const AUTHORIZATION: &str = "authorization";

impl Runtime {
    /// Opens the exchange that is to send `outgoing`: `reply` hears when the server's reply begins, or why
    /// there is no exchange.
    pub(super) fn open(
        &self,
        outgoing: Outgoing,
        about: About,
        reply: Reply,
    ) -> Option<OutboundId> {
        let now = self.ports.clock.now();
        let Outgoing {
            call,
            visit,
            endpoint,
            request,
        } = outgoing;
        let mut work = lock(&self.agents);
        // While the agents are held, as what stops one ends its exchanges after.
        let room = if self.admitted().is_stopped(&call.agent) {
            Err(Refusal::Stopped.into())
        } else if work.visit(&call.instance) != Some(visit) {
            Err(RuntimeError::AgentLeft)
        } else {
            work.exchanges.check_room(&call)
        };
        let exchange = Exchange {
            call,
            endpoint,
            about,
            since: now,
            unsent: Some(request),
            waits: Some(reply),
            heard: now,
            status: None,
            bytes: 0,
            reply: ReplyReader::default(),
        };
        if let Err(error) = room {
            drop(work);
            self.finish(exchange, Err(to_platform_error(&error)));
            return None;
        }
        Some(work.exchanges.open(exchange))
    }

    /// Sends the request of the exchange `id` once the desk has what signs in there, unless that is over.
    pub(super) fn send_out(&self, id: OutboundId) {
        let mut work = lock(&self.agents);
        let endpoint = work.exchanges.get(id).map(|it| it.endpoint.clone());
        drop(work);
        let Some(endpoint) = endpoint else {
            return;
        };
        match &endpoint.auth {
            EndpointAuth::None => self.dispatch(id, None),
            EndpointAuth::Key(header) => match self.kept_key(&endpoint, *header) {
                Some(key) => self.dispatch(id, Some(key)),
                None => self.end_exchange(id, Err(to_platform_error(&Refusal::NoKey))),
            },
            EndpointAuth::Broker(scopes) => {
                let tokens = Arc::clone(&self.tokens);
                let keep = move |token| lock(&tokens).push((id, token));
                self.get_token(desk_scopes(scopes), Box::new(keep));
                self.follow_tokens();
            }
        }
    }

    /// What signs in to `endpoint` with the key that the user keeps for it, if they do: in `header` if it
    /// has one of its own.
    fn kept_key(&self, endpoint: &Endpoint, header: Option<KeyHeader>) -> Option<Credential> {
        let entry = agent_entry(self.manifest.desk_id(), &endpoint.url);
        let key = self.ports.secrets.load(&entry).unwrap_or_else(|error| {
            tracing::warn!(%error, endpoint = endpoint.id, "cannot read the key of an endpoint");
            None
        })?;
        let Some(header) = header else {
            let bearer = authorization(&key, "Bearer")?;
            return Some((AUTHORIZATION.to_owned(), bearer));
        };
        let key = key.expose_secret().trim();
        (!key.is_empty()).then(|| (header.to_string(), key.into()))
    }

    /// Sends the requests that a token came for, and ends those that get none. Nobody holds the broker
    /// when they call this.
    pub(in crate::runtime) fn follow_tokens(&self) {
        let came = core::mem::take(&mut *lock(&self.tokens));
        for (id, token) in came {
            match token {
                Ok(Answer::Token(token)) => {
                    let bearer = format!("Bearer {}", token.expose()).into();
                    self.dispatch(id, Some((AUTHORIZATION.to_owned(), bearer)));
                }
                // The broker answers a request for a token with nothing else.
                Ok(_) => {}
                Err(error) => self.end_exchange(id, Err(error)),
            }
        }
    }

    /// Sends the request of the exchange `id`, unless that is over. The exchanges stay held meanwhile, so
    /// that the port hears of one before it hears that it ended.
    fn dispatch(&self, id: OutboundId, credential: Option<Credential>) {
        let mut work = lock(&self.agents);
        let request = work.exchanges.get(id).and_then(|it| it.unsent.take());
        if let Some(request) = request {
            self.ports.outbound.send(id, request, credential);
        }
    }

    /// Takes what came of a request to a model or an MCP server.
    pub fn on_outbound_report(&self, report: OutboundReport) {
        let OutboundReport { id, what } = report;
        let mut work = lock(&self.agents);
        let Some(exchange) = work.exchanges.get(id) else {
            return;
        };
        exchange.heard = self.ports.clock.now();
        let answer = match what {
            Reported::Began(status, headers) => Ok(exchange.began(status, headers)),
            Reported::Part(bytes) => exchange.part(&bytes),
            Reported::Over(ended) => {
                drop(work);
                return self.end_exchange(id, ended.map_err(|error| to_platform_error(&error)));
            }
        };
        if let Err(too_long) = answer {
            drop(work);
            return self.end_exchange(id, Err(too_long));
        }
        let reply = exchange.waits.take();
        drop(work);
        if let Some(reply) = reply {
            reply(answer);
        }
    }

    /// Ends the exchange `id`, unless it is over.
    pub(super) fn end_exchange(&self, id: OutboundId, ended: Result<(), PlatformError>) {
        let exchange = lock(&self.agents).exchanges.take(id);
        if let Some(exchange) = exchange {
            self.cut(id, exchange, ended);
        }
    }

    /// Ends what is under way for each call that `picks` accepts, because of `why`.
    pub(super) fn end_exchanges(&self, why: &RuntimeError, picks: impl Fn(&Call) -> bool) {
        let picked = lock(&self.agents).exchanges.take_those(picks);
        self.cut_all(picked, why);
    }

    /// Ends the exchanges that their agents have not read for too long.
    pub(super) fn end_unread(&self) {
        let now = self.ports.clock.now();
        let unread = lock(&self.agents).exchanges.take_unread(now);
        self.cut_all(unread, &RuntimeError::Unread);
    }

    fn cut_all(&self, exchanges: Vec<(OutboundId, Exchange)>, why: &RuntimeError) {
        for (id, exchange) in exchanges {
            self.cut(id, exchange, Err(to_platform_error(why)));
        }
    }

    /// Ends `exchange`, whose id was `id`, as its agent wants no more of it. A model whose reply has come, or
    /// some of it, has not failed then: OpenAI's SDK stops at the last event, before the server ends it.
    pub(super) fn give_up(&self, id: OutboundId, mut exchange: Exchange) {
        let withdrawn = to_platform_error(&Refusal::Withdrawn);
        if exchange.bytes == 0 || !matches!(exchange.about, About::Model(_)) {
            return self.cut(id, exchange, Err(withdrawn));
        }
        if let Some(reply) = exchange.waits.take() {
            reply(Err(withdrawn));
        }
        self.cut(id, exchange, Ok(()));
    }

    /// Ends `exchange`, whose id was `id`, in the port too if that has heard of it.
    pub(super) fn cut(&self, id: OutboundId, exchange: Exchange, ended: Result<(), PlatformError>) {
        if exchange.unsent.is_none() {
            self.ports.outbound.end(id);
        }
        self.finish(exchange, ended);
    }

    /// Records how `exchange` ended, and answers the call that waits for it.
    fn finish(&self, exchange: Exchange, ended: Result<(), PlatformError>) {
        let failed = exchange.failed(&ended);
        let now = self.ports.clock.now();
        let at = Reached {
            endpoint: &exchange.endpoint.id,
            status: exchange.status,
        };
        let done = match &exchange.about {
            About::Model(name) => Some(AgentEvent::ModelCalled {
                agent: Caller::App(&exchange.call.agent, &exchange.call.instance),
                model: ModelUse {
                    at,
                    name: name.as_deref(),
                    took: now.saturating_since(exchange.since),
                    input_tokens: exchange.reply.input(),
                    output_tokens: exchange.reply.output(),
                },
                failed,
            }),
            About::Tool(used) => Some(AgentEvent::Called {
                agent: used.agent(),
                tool: ToolUse {
                    at: Some(at),
                    ..used.tool(exchange.bytes, now)
                },
                failed,
            }),
            About::Protocol => None,
        };
        if let Some(done) = done {
            self.ports.audit.record(&Event::Agent(done));
        }
        if let Some(reply) = exchange.waits {
            reply(ended.map(|()| Answer::Value(None)));
        }
    }
}

impl Exchange {
    /// Why this has failed, having `ended` so, if it has. A tool has been used once the server's answer has
    /// come, whatever ends the exchange then: an agent may close its MCP client as soon as it has that.
    fn failed<'a>(&self, ended: &'a Result<(), PlatformError>) -> Option<Failure<'a>> {
        let used = matches!(self.about, About::Tool(_)) && self.reply.has_answer();
        match (ended, self.status) {
            (Err(error), _) if !used => Some(failure(error)),
            (_, Some(400..)) => Some(Failure {
                code: ErrorCode::Unavailable,
                reason: "the server answered with an error",
            }),
            _ => None,
        }
    }

    /// The answer that the reply has begun.
    fn began(&mut self, status: u16, mut headers: Vec<(String, String)>) -> Answer {
        self.status = Some(status);
        headers.retain(|(name, _)| passed_back(name));
        Answer::Reply(GatewayReply { status, headers })
    }

    /// The answer that the reply goes on with `bytes`, unless it is too long by now.
    fn part(&mut self, bytes: &[u8]) -> Result<Answer, PlatformError> {
        self.bytes += bytes.len();
        let fits = Limit::GatewayReplyBytes.check(self.bytes);
        fits.map_err(|error| to_platform_error(&error))?;
        if !matches!(self.about, About::Protocol) {
            self.reply.read(bytes);
        }
        Ok(Answer::Value(Some(STANDARD.encode(bytes).into())))
    }
}
