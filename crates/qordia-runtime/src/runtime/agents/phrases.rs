//! What the runtime says to people about agents: each text's name under the desk's strings
//! (`qordia.desk.`) and its English. `{agent}` is the agent's title.

use crate::runtime::texts::Phrase;

/// The title of an approval's window, and of the system's notification of it.
pub(super) const TITLE: Phrase = ("approvalTitle", "{agent} asks for your approval");

/// What an agent wants to do. `{app}` is an app's title, and the rest is as the agent wrote it.
pub(super) const ENTER: Phrase = ("wantsToEnter", "{agent} wants to use your desk");
pub(super) const FIND_APPS: Phrase = (
    "wantsApps",
    "{agent} wants to look up the apps of your desk",
);
pub(super) const LIST_WINDOWS: Phrase =
    ("wantsWindows", "{agent} wants to look up your open windows");
pub(super) const READ: Phrase = ("wantsToRead", "{agent} wants to read what is on {channel}");
pub(super) const LISTEN: Phrase = (
    "wantsToListen",
    "{agent} wants to read what apps share on {channel} from now on",
);
pub(super) const SHARE: Phrase = (
    "wantsToShare",
    "{agent} wants to share data with the apps on {channel}",
);
pub(super) const CLEAR: Phrase = (
    "wantsToClear",
    "{agent} wants to clear what is on {channel}",
);
pub(super) const RAISE: Phrase = ("wantsToRaise", "{agent} wants {app} to handle {intent}");
pub(super) const OPEN: Phrase = ("wantsToOpen", "{agent} wants to open {app}");
pub(super) const MOVE: Phrase = ("wantsToMove", "{agent} wants to move a window of {app}");
pub(super) const RESIZE: Phrase = (
    "wantsToResize",
    "{agent} wants to change the size of a window of {app}",
);
pub(super) const FOCUS: Phrase = (
    "wantsToFocus",
    "{agent} wants to bring a window of {app} to the front",
);
pub(super) const CLOSE: Phrase = ("wantsToClose", "{agent} wants to close a window of {app}");
pub(super) const SAVE: Phrase = (
    "wantsToSave",
    "{agent} wants to save your windows as the workspace “{workspace}”",
);
pub(super) const REPLACE: Phrase = (
    "wantsToReplace",
    "{agent} wants to save your windows as the workspace “{workspace}”, in place of the one you have",
);
pub(super) const RESTORE: Phrase = (
    "wantsToRestore",
    "{agent} wants to close your windows and open the workspace “{workspace}”",
);
pub(super) const NOTIFY: Phrase = ("wantsToNotify", "{agent} wants to show you a notification");
pub(super) const OUTSIDE: Phrase = (
    "wantsToUseOutside",
    "{agent} wants to use “{tool}”, a tool of a server outside the desk",
);
/// The `{channel}` of an agent that listens where it goes, as it may join any user channel.
pub(super) const ITS_CHANNEL: Phrase = ("anyUserChannel", "every user channel it joins");

/// The labels of what an approval is about.
pub(super) const AGENT: Phrase = ("approvalAgent", "Agent");
pub(super) const APP: Phrase = ("approvalApp", "App");
pub(super) const SERVER: Phrase = ("approvalServer", "Server");
pub(super) const CONTEXT: Phrase = ("approvalContext", "Type of data");
/// The program that an agent runs in, or that the desk cannot tell, and the one that connected.
pub(super) const PROGRAM: Phrase = ("approvalProgram", "Program");
pub(super) const NO_PROGRAM: Phrase = ("approvalNoProgram", "The desk cannot tell");
pub(super) const THROUGH: Phrase = ("approvalThrough", "Through");
/// What comes of letting an agent in.
pub(super) const ENTERED: Phrase = (
    "approvalEntered",
    "It can then read what this desk lets it, and asks before it changes anything.",
);
/// What heads the text an agent wrote, and how much more of it there is, with `{count}`.
pub(super) const WRITTEN: Phrase = ("approvalWritten", "Written by {agent}:");
pub(super) const MORE: Phrase = ("approvalMore", "and {count} more");

/// The answers.
pub(super) const DENY: Phrase = ("deny", "Deny");
pub(super) const ONCE: Phrase = ("allowOnce", "Allow once");
pub(super) const UNTIL_SIGN_OUT: Phrase = ("allowUntilSignOut", "Allow until sign-out");
/// In its place on a desk that users do not sign in to.
pub(super) const UNTIL_QUIT: Phrase = ("allowUntilQuit", "Allow until the desk closes");
/// What that answer covers: what an agent may send with it is up to the agent, and so is which window
/// it changes.
pub(super) const COVERS_SAME: Phrase = (
    "allowsAgain",
    "Until then, {agent} could do this again without asking.",
);
pub(super) const COVERS_CONTENT: Phrase = (
    "allowsAnyContent",
    "Until then, {agent} could do this again with anything it writes, without asking.",
);
pub(super) const COVERS_WINDOWS: Phrase = (
    "allowsAnyWindow",
    "Until then, {agent} could do this to any window of the desk, without asking.",
);
pub(super) const COVERS_PROGRAM: Phrase = (
    "allowsProgram",
    "Until then, {agent} could come back from this program without asking.",
);
/// What becomes of an approval without an answer, with `{seconds}`.
pub(super) const WAIT: Phrase = ("approvalWait", "No answer in {seconds} seconds means no.");

/// The title of a window that an agent changed, whose own is `{title}`.
pub(in crate::runtime) const CHANGED: Phrase = ("changedByAgent", "{title} (changed by {agent})");
/// The tray's submenu of agents, one that the user stopped, the item that stops one, and what one did
/// with `{tool}`.
pub(super) const AGENTS: Phrase = ("agents", "Agents");
pub(super) const STOPPED: Phrase = ("agentStopped", "{agent} (stopped)");
pub(super) const STOP: Phrase = ("stopAgent", "Stop {agent}");
pub(super) const ALLOWED: Phrase = ("agentAllowed", "{tool}: allowed");
pub(super) const REFUSED: Phrase = ("agentRefused", "{tool}: refused");
