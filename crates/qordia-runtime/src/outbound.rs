//! The `Outbound` port: what the desk's agents ask of models and MCP servers outside it.

use qordia_agents::OutsideRequest;
use qordia_auth::SecretString;
use qordia_core::{Classify, ErrorCode};

/// Names one exchange with a server, so that a report about one that is over is known for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutboundId(pub u64);

/// The header that signs in to a server, by its name in lower case, and its value.
pub type Credential = (&'static str, SecretString);

/// The `Outbound` port: carries requests out, and the replies back as the caller asks for more. Its
/// methods return at once and never call back. Each `send` and each `more` comes to one
/// [`OutboundReport`], unless the exchange is ended first.
pub trait Outbound: Send + Sync {
    /// Sends `request`, signed in with `credential`, and follows no redirect. Reports
    /// [`Reported::Began`] once the reply begins, or [`Reported::Over`] if none does.
    fn send(&self, id: OutboundId, request: OutsideRequest, credential: Option<Credential>);

    /// Reads on in the reply of `id`: reports what has come since as a [`Reported::Part`], once there is
    /// any, or [`Reported::Over`]. No more than about one part of the reply is read ahead of this.
    fn more(&self, id: OutboundId);

    /// Forgets `id`, which ends its request if that is under way. Every exchange ends with this.
    fn end(&self, id: OutboundId);
}

/// What came of the exchange `id`.
#[derive(Debug)]
pub struct OutboundReport {
    /// The exchange.
    pub id: OutboundId,
    /// What came of it.
    pub what: Reported,
}

/// What came of an exchange.
#[derive(Debug, PartialEq, Eq)]
pub enum Reported {
    /// The reply began, with this status and these headers, their names in lower case.
    Began(u16, Vec<(String, String)>),
    /// The next bytes of the reply, at most [`Limit::GatewayPartBytes`](qordia_core::Limit).
    Part(Vec<u8>),
    /// The reply is over, or why there is none or no more of it.
    Over(Result<(), OutboundError>),
}

/// Why a server did not reply, or not to the end.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OutboundError {
    /// The server took too long.
    #[error("the server took too long")]
    TimedOut,
    /// The server cannot be reached, or broke off.
    #[error("no whole reply came from the server: {0}")]
    Failed(String),
    /// What signs in holds what no header may.
    #[error("what signs in to the server holds what no header may")]
    Credential,
}

impl Classify for OutboundError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::TimedOut => ErrorCode::Timeout,
            Self::Failed(_) | Self::Credential => ErrorCode::Unavailable,
        }
    }
}
