//! The rules a desk has for some of its apps, such as agents: a port that the desktop agent asks
//! before it does what an instance asks for, and before it gives an instance a context.

use qordia_core::{AppId, InstanceId};
use qordia_types::fdc3::{AppRequest, AppRequestMeta, IntentResult};

use crate::agent::Agent;
use crate::turn::Turn;

/// What an instance asks the desktop agent for.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    /// The instance.
    pub instance: &'a InstanceId,
    /// The id of its app.
    pub app: &'a str,
    /// The `requestUuid` of its request.
    pub request: &'a str,
    /// The type of its request, such as `broadcastRequest`.
    pub kind: &'static str,
    /// What it asks for.
    pub operation: Operation<'a>,
}

/// A request, and for a raise what comes of it.
#[derive(Clone, Copy, Debug)]
pub enum Operation<'a> {
    /// Any request but a raise.
    Request(&'a AppRequest),
    /// `raiseIntent` or `raiseIntentForContext`.
    Raise {
        /// The app whose running instance would take the intent, and the intent. `None` when it
        /// would start an app or leave the user a choice, or would fail.
        to: Option<(&'a AppId, &'a str)>,
    },
}

/// What the desk's rules say to an [`Ask`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The desktop agent answers it.
    Allow,
    /// The instance gets an error: `AccessDenied` for a request about channels, and
    /// `ResolverUnavailable` for one about apps and intents.
    Refuse,
}

/// What an app is about to be given that another app sent.
#[derive(Clone, Copy, Debug)]
pub enum Given<'a> {
    /// A context on a channel, or the news that it was cleared.
    Context {
        /// The channel.
        channel: &'a str,
        /// The type of the context, or `None` when the contexts of every type were cleared.
        context_type: Option<&'a str>,
        /// The id of the app that sent it or cleared it.
        source: &'a str,
    },
    /// The context another app opens it with.
    Opening,
    /// The result of an intent it raised.
    Result {
        /// The id of the app that handled the intent.
        source: &'a str,
        /// The result.
        result: &'a IntentResult,
    },
}

/// The desk's rules. An intent raised at an app is not asked about: it goes only to an app that
/// declares it or listens for it, and `asks` decides who may listen.
pub trait Judge {
    /// Whether an instance may do what it asks for. Asked once for each request, as it is
    /// answered.
    fn asks(&self, ask: Ask<'_>) -> Verdict;

    /// Whether the app `to` may have `given`.
    fn gives(&self, to: &str, given: Given<'_>) -> bool;
}

impl Agent {
    /// Whether the desk's rules refuse `from` the `operation` it asks for with `request`, of the
    /// type `kind`.
    pub(crate) fn refuses(
        &self,
        turn: &Turn<'_>,
        from: &InstanceId,
        kind: &'static str,
        request: &AppRequestMeta,
        operation: Operation<'_>,
    ) -> bool {
        let connection = self.connections.get(from);
        connection.is_none_or(|connection| {
            let ask = Ask {
                instance: from,
                app: &connection.metadata.app_id,
                request: &request.request_uuid.0,
                kind,
                operation,
            };
            turn.judge().asks(ask) == Verdict::Refuse
        })
    }
}
