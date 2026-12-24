//! The rules a desk has for some of its apps, such as agents: a port that the desktop agent asks
//! before it does what an instance asks for, and before it gives an instance a context.

use qordia_core::{AppId, InstanceId};
use qordia_types::fdc3::{AppRequest, IntentResult};

use crate::agent::Agent;
use crate::codec;
use crate::turn::Turn;

/// What an instance asks the desktop agent for.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    /// The instance.
    pub instance: &'a InstanceId,
    /// The id of its app.
    pub app: &'a str,
    /// Its request.
    pub request: &'a AppRequest,
    /// Where its intent would go, if the request raises one. `None` for any other request, and for
    /// a raise that would leave the user a choice or fail.
    pub to: Option<Handler<'a>>,
}

/// The app that would take an intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler<'a> {
    /// The app.
    pub app: &'a AppId,
    /// The intent.
    pub intent: &'a str,
    /// Whether an instance of the app that runs would take it. If not, the raise starts one.
    pub runs: bool,
}

/// What the desk's rules say to an [`Ask`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The desktop agent answers it.
    Allow,
    /// The desktop agent does nothing, and keeps nothing of it. Whoever judges it gives the request
    /// to the agent again to have it answered, and by then may say otherwise.
    Hold,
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
    /// Whether an instance may do what it asks for. Asked once each time the agent is given a
    /// request, as it comes to answer it.
    fn asks(&self, ask: Ask<'_>) -> Verdict;

    /// Whether the app `to` may have `given`.
    fn gives(&self, to: &str, given: Given<'_>) -> bool;
}

impl Agent {
    /// Whether the desk's rules let the agent answer `request` of `from`, whose intent, if it
    /// raises one, would go `to` there. One that they refuse has its answer.
    pub(crate) fn may_answer(
        &self,
        turn: &mut Turn<'_>,
        from: &InstanceId,
        request: &AppRequest,
        to: Option<Handler<'_>>,
    ) -> bool {
        let connection = self.connections.get(from);
        let verdict = connection.map_or(Verdict::Refuse, |connection| {
            turn.judge().asks(Ask {
                instance: from,
                app: &connection.metadata.app_id,
                request,
                to,
            })
        });
        if verdict == Verdict::Refuse {
            let (_, asked) = codec::envelope(request);
            let meta = self.reply(turn, from, asked);
            if let Some(response) = codec::refusal(request, &meta) {
                turn.send_response(from, response);
            }
        }
        verdict == Verdict::Allow
    }
}
