//! What an approval's window says. The desk's own words say who asks and for what. What an agent
//! wrote stands apart from them, as its own.

use qordia_agents::{
    APPROVAL_WAIT, Act, Program, Scope, Wish, arguments, fields, quoted, quoted_end,
};
use qordia_core::{AppId, InstanceId};
use qordia_fdc3::user_channel;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::ArrangeWindowsAction;
use qordia_types::choice_requested_v1::ChoiceApp;
use qordia_types::fdc3::AppRequest;
use qordia_windows::{ApprovalText, Written};
use qordia_workspace::Key;
use serde_json::{Map, Value};

use super::approving::{Held, Next};
use super::phrases as says;
use super::planning::Plan;
use crate::error::RuntimeError;
use crate::runtime::Runtime;
use crate::runtime::modules::known_as;
use crate::runtime::texts::{Phrase, Texts};

/// What an agent wants, the app that it is about, if it is about one, and what else it names.
type Wants = (Phrase, Option<ChoiceApp>, Option<(&'static str, String)>);

/// The values that an approval shows, each with its name, and how many more there are.
type Shown = (Vec<(String, String)>, usize);

impl Runtime {
    /// What the window says that asks the user for `wish`, for which `held` waits. They may allow it
    /// until they sign out if it is `lasting`.
    ///
    /// # Errors
    ///
    /// [`RuntimeError`] when it names something the desk does not have.
    pub(super) fn approval_text(
        &self,
        wish: &Wish,
        held: &Held,
        lasting: bool,
    ) -> Result<ApprovalText, RuntimeError> {
        let texts = self.texts();
        let agent = known_as(self.any_app(&wish.agent)?.into(), &texts);
        let (wants, app, named) = self.wants(&wish.act, &texts)?;
        let (kind, written) = written(held);
        let own = |phrase| texts.phrase(phrase, &[]);
        let known = |known: &ChoiceApp| format!("{} ({})", known.title, known.app_id);
        let mut about = vec![(own(says::AGENT), known(&agent))];
        about.extend(app.iter().map(|app| (own(says::APP), known(app))));
        about.extend(kind.map(|kind| (own(says::CONTEXT), quoted(kind))));
        about.extend(self.server(&wish.act).map(|at| (own(says::SERVER), at)));
        let program = wish.act.program();
        about.extend(program.into_iter().flat_map(|it| runs_in(it, own)));
        let seconds = APPROVAL_WAIT.as_secs().to_string();
        let by = [("agent", agent.title.as_str())];
        Ok(ApprovalText {
            lang: self.own_lang(&texts),
            title: texts.phrase(says::TITLE, &by),
            wants: sentence(wants, &agent, app.as_ref(), named.as_ref(), &texts),
            then: program.map(|_| own(says::ENTERED)),
            about,
            written: written
                .filter(|(shown, _)| !shown.is_empty())
                .map(|(fields, more)| Written {
                    by: texts.phrase(says::WRITTEN, &by),
                    fields,
                    more: (more > 0)
                        .then(|| texts.phrase(says::MORE, &[("count", &more.to_string())])),
                }),
            deny: own(says::DENY),
            once: own(says::ONCE),
            lasting: wish.act.scope().filter(|_| lasting).map(|scope| {
                let until = match self.manifest.auth() {
                    Some(_) => says::UNTIL_SIGN_OUT,
                    None => says::UNTIL_QUIT,
                };
                (own(until), texts.phrase(covers(scope), &by))
            }),
            wait: texts.phrase(says::WAIT, &[("seconds", &seconds)]),
        })
    }

    /// The MCP server whose tool `act` uses, if it does: its endpoint, and where that is.
    fn server(&self, act: &Act) -> Option<String> {
        let Act::Outside { endpoint: id, .. } = act else {
            return None;
        };
        let mut endpoints = self.manifest.endpoints().iter();
        let endpoint = endpoints.find(|endpoint| endpoint.id == *id)?;
        Some(format!(
            "{id} ({})",
            endpoint.url.origin().ascii_serialization()
        ))
    }

    /// The sentence for `act`, and what it names.
    fn wants(&self, act: &Act, texts: &Texts<'_>) -> Result<Wants, RuntimeError> {
        let known = |id: &AppId| {
            let who = self.member(id);
            let who = who.ok_or_else(|| RuntimeError::UnknownApp(id.clone()))?;
            Ok::<_, RuntimeError>(Some(known_as(who, texts)))
        };
        let on = |channel: &str| Some(("channel", channel_name(channel)));
        Ok(match act {
            Act::Enter(_) => (says::ENTER, None, None),
            Act::FindApps => (says::FIND_APPS, None, None),
            Act::ListWindows => (says::LIST_WINDOWS, None, None),
            Act::Read(channel) => (says::READ, None, on(channel)),
            Act::Listen(Some(channel)) => (says::LISTEN, None, on(channel)),
            Act::Listen(None) => {
                let any = texts.phrase(says::ITS_CHANNEL, &[]);
                (says::LISTEN, None, Some(("channel", any)))
            }
            Act::Share(channel) => (says::SHARE, None, on(channel)),
            Act::Clear(channel) => (says::CLEAR, None, on(channel)),
            Act::Raise { app, intent } => {
                let intent = ("intent", quoted(intent));
                (says::RAISE, known(app)?, Some(intent))
            }
            Act::Open(app) => {
                let directory = &self.admitted().directory;
                let app = match directory.named(app) {
                    Some(app) => app.clone(),
                    None => AppId::parse(app)?,
                };
                (says::OPEN, known(&app)?, None)
            }
            Act::Arrange { how, window } => {
                let app = &self.app_of(&InstanceId::parse(window)?)?.id;
                let wants = match how {
                    ArrangeWindowsAction::Move => says::MOVE,
                    ArrangeWindowsAction::Resize => says::RESIZE,
                    ArrangeWindowsAction::Focus => says::FOCUS,
                    ArrangeWindowsAction::Close => says::CLOSE,
                };
                (wants, known(app)?, None)
            }
            Act::Save(name) => (says::SAVE, None, Some(("workspace", quoted(name)))),
            Act::Replace(name) => (says::REPLACE, None, Some(("workspace", quoted(name)))),
            Act::Restore(name) => {
                let key = Key::parse(name)?;
                self.workspace(self.user()?, &key)?;
                (says::RESTORE, None, Some(("workspace", quoted(name))))
            }
            Act::Notify => (says::NOTIFY, None, None),
            Act::Outside { tool, .. } => (says::OUTSIDE, None, Some(("tool", quoted(tool)))),
        })
    }
}

/// The sentence `wants` of `agent`, about `app` and what is `named`.
fn sentence(
    wants: Phrase,
    agent: &ChoiceApp,
    app: Option<&ChoiceApp>,
    named: Option<&(&str, String)>,
    texts: &Texts<'_>,
) -> String {
    let mut values = vec![("agent", agent.title.as_str())];
    values.extend(app.map(|app| ("app", app.title.as_str())));
    values.extend(named.map(|(name, value)| (*name, value.as_str())));
    texts.phrase(wants, &values)
}

/// The program that an agent runs in, and the one that connected, each with its label as `own` says it.
fn runs_in(program: &Program, own: impl Fn(Phrase) -> String) -> Vec<(String, String)> {
    let path = program.path.as_deref().map(quoted_end);
    let path = path.unwrap_or_else(|| own(says::NO_PROGRAM));
    let through = program.through.as_deref().map(quoted_end);
    let through = through.map(|through| (own(says::THROUGH), through));
    [(own(says::PROGRAM), path)]
        .into_iter()
        .chain(through)
        .collect()
}

/// What an agent wrote for what `held` waits to do, as an approval shows it, and its type if it is a
/// context.
fn written(held: &Held) -> (Option<&str>, Option<Shown>) {
    if let Held::Use(_, Next::Outside(_, given)) = held {
        return (None, Some(arguments(given)));
    }
    let Some((context, metadata)) = context(held) else {
        return (None, None);
    };
    let kind = context.get("type").and_then(Value::as_str);
    (kind, Some(fields(context, metadata)))
}

/// The context that goes to other apps once `held` may go on, with the metadata that the agent gives with
/// it, or the notification.
fn context(held: &Held) -> Option<(&Map<String, Value>, Option<&Value>)> {
    let Held::Use(_, next) = held else {
        return None;
    };
    let request = match next {
        Next::Outside(..) => return None,
        Next::Request(request) => request,
        Next::Call { plan, .. } => match plan {
            Plan::Ask(request, _) => request,
            Plan::Run(Command::CreateNotification, args) => {
                return Some((args.get("notification")?.as_object()?, None));
            }
            _ => return None,
        },
    };
    let (context, metadata) = match &**request {
        AppRequest::BroadcastRequest { payload, .. } => (&payload.context, &payload.metadata),
        AppRequest::OpenRequest { payload, .. } => (payload.context.as_ref()?, &payload.metadata),
        AppRequest::RaiseIntentRequest { payload, .. } => (&payload.context, &payload.metadata),
        AppRequest::RaiseIntentForContextRequest { payload, .. } => {
            (&payload.context, &payload.metadata)
        }
        _ => return None,
    };
    Some((context.0.as_object()?, metadata.as_deref()))
}

/// What allowing something of this `scope` until sign-out covers.
const fn covers(scope: Scope) -> Phrase {
    match scope {
        Scope::Same => says::COVERS_SAME,
        Scope::AnyContent => says::COVERS_CONTENT,
        Scope::AnyWindow => says::COVERS_WINDOWS,
        Scope::SameProgram => says::COVERS_PROGRAM,
    }
}

/// The channel `id` for people: a user channel by its name, and an app's by the id its app gave it.
fn channel_name(id: &str) -> String {
    user_channel(id).map_or_else(|| quoted(id), |channel| channel.name.to_owned())
}
