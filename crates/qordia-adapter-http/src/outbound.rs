//! `Outbound` over HTTPS: requests to models and MCP servers, whose replies are read at most one part
//! ahead of the caller.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use qordia_agents::{Method, OutsideRequest};
use qordia_core::{Limit, lock};
use qordia_manifest::is_this_computer;
use qordia_runtime::{Credential, Outbound, OutboundError, OutboundId, OutboundReport, Reported};
use reqwest::header::{ACCEPT_ENCODING, HeaderName, HeaderValue, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{Client, Response};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use crate::network::{Connections, Network, NetworkError, built};
use crate::{authorized, failed};

/// How long a server may send nothing, as a model may think for minutes before it says a word.
const SILENCE: Duration = Duration::from_mins(10);

/// How long a whole exchange may take.
const DEADLINE: Duration = Duration::from_mins(60);

/// What the desk calls itself, as some servers refuse a client that has no name.
const CLIENT: &str = concat!("Qordia/", env!("CARGO_PKG_VERSION"));

/// Sends requests from `tasks`, and reports what comes of them.
#[derive(Debug)]
pub struct HttpOutbound {
    client: Client,
    /// For servers on this computer, which a proxy would look for on its own.
    local: Client,
    tasks: Handle,
    reports: mpsc::Sender<OutboundReport>,
    exchanges: Mutex<BTreeMap<OutboundId, Exchange>>,
}

/// An exchange, until it is ended.
#[derive(Debug)]
struct Exchange {
    /// Tells the task that the caller wants more.
    more: mpsc::Sender<()>,
    task: AbortHandle,
}

impl HttpOutbound {
    /// Clients on `network` whose requests run on `tasks`. Each report waits for room in `reports`.
    ///
    /// # Errors
    ///
    /// When a client cannot be made.
    pub fn new(
        network: &Network,
        tasks: Handle,
        reports: mpsc::Sender<OutboundReport>,
    ) -> Result<Self, NetworkError> {
        // An agent asks the same few servers again and again. If one closes a kept connection just as a
        // request goes out, that fails, and the agent's SDK decides whether to send it again.
        let client = || network.builder(Policy::none(), DEADLINE, Connections::Kept, Some(SILENCE));
        Ok(Self {
            client: built(client())?,
            local: built(client().no_proxy())?,
            tasks,
            reports,
            exchanges: Mutex::default(),
        })
    }
}

impl Outbound for HttpOutbound {
    fn send(&self, id: OutboundId, request: OutsideRequest, credential: Option<Credential>) {
        let (more, wanted) = mpsc::channel(1);
        let is_local = is_this_computer(&request.url);
        let client = if is_local { &self.local } else { &self.client };
        let request = signed(client, request, credential.as_ref());
        let (client, to) = (client.clone(), self.reports.clone());
        // Held until the exchange is kept, as its first report may come at once.
        let mut exchanges = lock(&self.exchanges);
        let task = self.tasks.spawn(async move {
            let reports = Reports { id, to };
            let over = match request {
                Ok(request) => carry(&client, request, wanted, &reports).await,
                Err(error) => Err(error),
            };
            reports.tell(Reported::Over(over)).await;
        });
        let task = task.abort_handle();
        exchanges.insert(id, Exchange { more, task });
    }

    fn more(&self, id: OutboundId) {
        if let Some(exchange) = lock(&self.exchanges).get(&id) {
            // One that is asked already gives what it has.
            let _asked = exchange.more.try_send(());
        }
    }

    fn end(&self, id: OutboundId) {
        if let Some(exchange) = lock(&self.exchanges).remove(&id) {
            exchange.task.abort();
        }
    }
}

/// Where the reports of one exchange go.
struct Reports {
    id: OutboundId,
    to: mpsc::Sender<OutboundReport>,
}

impl Reports {
    /// Reports `what`, once there is room.
    async fn tell(&self, what: Reported) {
        let id = self.id;
        // It fails only once the desk has closed, and then nobody waits for it.
        let _told = self.to.send(OutboundReport { id, what }).await;
    }
}

/// Sends `request`, and reports the start of the reply, and what has come since each time that more is
/// `wanted`. Gives how the reply ended, once the caller has the rest of it.
async fn carry(
    client: &Client,
    request: reqwest::Request,
    mut wanted: mpsc::Receiver<()>,
    reports: &Reports,
) -> Result<(), OutboundError> {
    let mut reply = client.execute(request).await.map_err(refused)?;
    let began = Reported::Began(reply.status().as_u16(), headers(&reply));
    reports.tell(began).await;
    let part = Limit::GatewayPartBytes.max();
    let (mut come, mut over, mut asked) = (Vec::new(), None, false);
    loop {
        if asked && !come.is_empty() {
            let later = come.split_off(come.len().min(part));
            let now = core::mem::replace(&mut come, later);
            reports.tell(Reported::Part(now)).await;
            asked = false;
        } else if asked && let Some(over) = over {
            return over;
        }
        tokio::select! {
            more = wanted.recv(), if !asked => match more {
                Some(()) => asked = true,
                // The exchange was ended, and this task with it, so there is nothing to report.
                None => core::future::pending().await,
            },
            chunk = reply.chunk(), if over.is_none() && come.len() < part => match chunk {
                Ok(Some(chunk)) => come.extend_from_slice(&chunk),
                Ok(None) => over = Some(Ok(())),
                Err(error) => over = Some(Err(refused(error))),
            },
        }
    }
}

/// `request` for `client`, signed in with `credential`.
fn signed(
    client: &Client,
    request: OutsideRequest,
    credential: Option<&Credential>,
) -> Result<reqwest::Request, OutboundError> {
    let method = match request.method {
        Method::Get => reqwest::Method::GET,
        Method::Post => reqwest::Method::POST,
        Method::Delete => reqwest::Method::DELETE,
    };
    let mut to_send = client.request(method, request.url);
    for (name, value) in &request.headers {
        to_send = to_send.header(name, value);
    }
    if let Some((name, value)) = credential {
        to_send = authorized(to_send, name, value).ok_or(OutboundError::Credential)?;
    }
    // The body as it is, as the caller's own client would have to know that it was compressed.
    let to_send = to_send
        .header(ACCEPT_ENCODING, "identity")
        .header(USER_AGENT, CLIENT)
        .body(request.body);
    to_send.build().map_err(refused)
}

/// What `error` says of a server.
fn refused(error: reqwest::Error) -> OutboundError {
    if error.is_timeout() {
        OutboundError::TimedOut
    } else {
        OutboundError::Failed(failed(error))
    }
}

/// The headers of `reply` that are text.
fn headers(reply: &Response) -> Vec<(String, String)> {
    let text = |(name, value): (&HeaderName, &HeaderValue)| {
        Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
    };
    reply.headers().iter().filter_map(text).collect()
}
