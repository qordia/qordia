//! The runtime's own text, which the host shows.

use qordia_core::{AppId, Timestamp};
use qordia_types::CommandInfo;

/// What the desk's tray and About page say, in the user's locale.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeskText {
    /// The locale it is in, such as `fr`.
    pub lang: String,
    /// The tray's tooltip: the desk's name, and whether machine policy leaves the computer
    /// unmanaged.
    pub tooltip: String,
    /// The modules' commands, which the tray lists first.
    pub commands: Vec<CommandInfo>,
    /// The tray's submenu of the desk's agents, while there is one to show.
    pub agents: Option<AgentsText>,
    /// The tray's item that collects diagnostics.
    pub collect_diagnostics: String,
    /// The About page's title and the tray's item that opens it, when the desk has a theme.
    pub about: Option<String>,
    /// The tray's item that signs the user out, on a desk users sign in to.
    pub sign_out: Option<String>,
    /// The tray's item that ends the desk.
    pub quit: String,
    /// The About page's labels of the desk, the runtime and the theme.
    pub about_labels: [String; 3],
    /// The About page's link to the licences of what the runtime holds.
    pub about_notices: String,
}

/// What the tray says of the desk's agents: those that are on the desk, and those the user stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentsText {
    /// The submenu's title.
    pub title: String,
    /// The agents, by id.
    pub agents: Vec<AgentText>,
}

/// What the tray says of one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentText {
    /// Its app.
    pub app: AppId,
    /// Its name, and whether the user stopped it.
    pub title: String,
    /// The last few things it did, the latest first.
    pub did: Vec<AgentAction>,
    /// The item that stops it, unless the user has.
    pub stop: Option<String>,
}

/// Something an agent did, or was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentAction {
    /// When.
    pub at: Timestamp,
    /// What.
    pub text: String,
}

/// What the page in place of an app's says, once that has failed too often, in the user's locale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedText {
    /// The locale it is in, such as `fr`.
    pub lang: String,
    /// What happened.
    pub title: String,
    /// Why the app is not there.
    pub why: String,
    /// The link that loads the app again.
    pub again: String,
}

/// A question to the user, in their locale, with two answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// What happened.
    pub title: String,
    /// What the answers do.
    pub text: String,
    /// The answer that changes something.
    pub yes: String,
    /// The answer that changes nothing.
    pub no: String,
}
