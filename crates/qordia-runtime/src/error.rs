//! The runtime's one error type.

use core::fmt::Display;

use qordia_agents::Refusal;
use qordia_auth::AuthError;
use qordia_core::{AppId, Classify, CoreError, ErrorCode, Limit};
use qordia_fdc3::Rejection;
use qordia_manifest::{Permission, RouteRefusal};
use qordia_modules::ModuleId;
use qordia_permissions::{Command, Denied};
use qordia_types::PlatformError;
use qordia_windows::{HostError, WindowError};
use qordia_workspace::{Key, StoreError};

use crate::processes::NotStarted;

/// Why a runtime command failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RuntimeError {
    /// The desk has no app with this id, or not for its user.
    #[error("the desk has no app `{0}`")]
    UnknownApp(AppId),
    /// The app is not a web app, so the desk has no window of it to open.
    #[error("the desk opens no window of app `{0}`: it is not a web app")]
    NoWindows(AppId),
    /// The program of a native app did not start.
    #[error("app `{0}` did not start: {reason}", reason = .1.reason)]
    NotStarted(AppId, NotStarted),
    /// Nothing starts programs here.
    #[error("native apps start only in the Qordia runtime")]
    NoNatives,
    /// The desk does not have the windows of native apps.
    #[error("a native app has its own windows, which the desk cannot control")]
    NativeWindow,
    /// The desk runs headless, so it opens no window.
    #[error("the desk runs headless, so it opens no window")]
    Headless,
    /// The app runs, its program cannot be given anything more, and the desk runs one at a time.
    #[error("app `{0}` runs already, and the desk runs one of it at a time")]
    RunsAlready(AppId),
    /// The app is neither of `type` `other` nor a native app that speaks FDC3, so no program joins the
    /// desk as it.
    #[error(
        "no program joins the desk's local bridge as app `{0}`: only one of `type` `other` does, or a native app with `fdc3`"
    )]
    JoinsNever(AppId),
    /// The program says that it is an agent, and the desk's manifest does not make its app one.
    #[error("app `{0}` is no agent: it needs an `agent` section in the desk's manifest")]
    NotAnAgent(AppId),
    /// A malformed id, or a cap from [`Limit`].
    #[error(transparent)]
    Core(#[from] CoreError),
    /// The window registry refused: a window cap, an unknown instance, or a window that is
    /// still opening.
    #[error(transparent)]
    Window(#[from] WindowError),
    /// The window host refused the request.
    #[error(transparent)]
    Host(#[from] HostError),
    /// The desktop agent refused an input, such as a malformed FDC3 message.
    #[error(transparent)]
    Agent(#[from] Rejection),
    /// There is no token, or no sign-in.
    #[error(transparent)]
    Auth(#[from] AuthError),
    /// State or a layout cannot be read or saved.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The manifest has no `auth` section.
    #[error("users do not sign in to this desk")]
    NoSignIn,
    /// The manifest has no `state.remote` section, or the service for workspaces does not know the
    /// desk's roles.
    #[error("this desk has no state service that lets the team's admins publish")]
    NoPublishing,
    /// The desk grants no role with this name.
    #[error("the desk has no role `{0}`")]
    UnknownRole(String),
    /// The caller may not do what it asked.
    #[error(transparent)]
    Denied(#[from] Denied),
    /// Only an app's page may call this.
    #[error("only an app's page can call `{}`", .0.name())]
    NotAnApp(Command),
    /// A module granted a permission that only one module of the desk uses, the first granted
    /// it, which is another.
    #[error("only module `{holder}`, the first granted `{permission}`, uses it on this desk")]
    NotTheHolder {
        /// The module that uses it.
        holder: ModuleId,
        /// The permission.
        permission: Permission,
    },
    /// An agent may not do what it asked, or be on the desk.
    #[error(transparent)]
    Refused(#[from] Refusal),
    /// The app whose intent an agent's tool raises, or as which a program joins the desk, does not run.
    #[error("app `{0}` does not run now")]
    NotRunning(AppId),
    /// The program has another connection to the desk now, which takes the place of this one.
    #[error("the program joined the desk again over another connection")]
    JoinedAgain,
    /// The desk started the program for a user who is not signed in now.
    #[error("the desk started app `{0}` for another user")]
    AnotherUser(AppId),
    /// The agent left the desk before a tool it called answered.
    #[error("the agent left the desk before the tool answered")]
    AgentLeft,
    /// An agent asks for something outside the desk from a page or program that has yet to join it.
    #[error("the agent has yet to join the desk: a page has once `window.fdc3.getInfo()` resolves")]
    NotJoined,
    /// An agent asks for more of a reply that is over, has not begun, or that it is reading already.
    #[error("`callId` names no request whose reply can be read now")]
    NothingToRead,
    /// An agent read nothing of a reply for too long.
    #[error("the agent left the reply unread for too long")]
    Unread,
    /// Only a desk started with `--dev` may be inspected.
    #[error("`desk.inspect` works only on a desk started with `--dev`")]
    NotDev,
    /// No module of the desk contributes a command with this id.
    #[error("no module of the desk contributes the command `{0}`")]
    NoCommand(String),
    /// A module may handle only the commands it contributes.
    #[error("`{command}` is module `{owner}`'s command, and only it handles it")]
    NotOwnCommand {
        /// The command.
        command: String,
        /// The module that contributes it.
        owner: ModuleId,
    },
    /// The module declares no setting with this name.
    #[error("module `{module}` declares no setting `{setting}`")]
    NoSetting {
        /// The module.
        module: ModuleId,
        /// The setting.
        setting: String,
    },
    /// The module runs no interceptor with this id on the desk.
    #[error(
        "module `{module}` runs no interceptor `{interceptor}` on this desk: list it under \
         `contributes.interceptors` in its qordia-module.json; past the desk's first {most}, an \
         interceptor is left out",
        most = Limit::InterceptorsPerChain.max()
    )]
    NoInterceptor {
        /// The module.
        module: ModuleId,
        /// The interceptor's id.
        interceptor: String,
    },
    /// The command's module does not handle it now: its page has not loaded, or it never asked.
    #[error("module `{module}` does not handle `{command}` now")]
    NotHandled {
        /// The module.
        module: ModuleId,
        /// The command.
        command: String,
    },
    /// The arguments of a call do not fit its command.
    #[error("{0}")]
    BadCall(String),
    /// A window cannot open at the route a call gives.
    #[error(transparent)]
    Route(#[from] RouteRefusal),
    /// The runtime is still starting.
    #[error("the desk is still starting")]
    Starting,
    /// The window a call waited for closed before it opened.
    #[error("the window closed before it opened")]
    NeverOpened,
    /// Nobody saved a workspace under this name.
    #[error("there is no workspace `{}`", .0.as_str())]
    NoWorkspace(Key),
    /// The desk's windows are opening or closing, so it cannot be saved, and no other may open.
    #[error("the desk's windows are opening or closing")]
    Unsettled,
    /// The user has no window open, and opening a workspace without one would close every window.
    #[error("no window is open, so there is nothing to save")]
    NothingToSave,
    /// Windows do not snap together: they cannot on this system, or the settings have it so.
    #[error("windows do not snap together on this desk now")]
    NoSnapping,
    /// Windows do not share frames: they cannot on this system, or the settings have it so.
    #[error("windows do not share a frame on this desk now")]
    NoTabs,
    /// A window of a fixed size cannot share a frame, which has any.
    #[error("a window whose size its user cannot change cannot be a tab")]
    FixedSize,
    /// The window shares its frame with one that the app or module may not control.
    #[error("the window shares its frame with one that this app may not control")]
    SharedFrame,
    /// A window is not where it could be snapped to another, or moved with its group.
    #[error(
        "the user is dragging a window, or one is minimised, maximised, snapped by the system or on another virtual desktop"
    )]
    CannotSnap,
    /// The screen has no room for a window at that side of another.
    #[error("there is no room for the window there")]
    NoRoom,
    /// The window a call waited for has not opened in time.
    #[error("the window has not opened in time")]
    OpenTimeout,
    /// The desk's theme does not resolve, which its checks as the desk starts rule out.
    #[error("the desk's theme does not resolve: {0}")]
    Theme(String),
    /// Machine policy locks the setting, or the key of the command, with this id, so the user
    /// may not change it.
    #[error("machine policy locks `{0}`, so it cannot be changed")]
    Locked(String),
    /// The desk has no setting with this id.
    #[error("the desk has no setting `{0}`")]
    UnknownSetting(String),
    /// Another command has a key that overlaps the one a user gives a command.
    #[error("`{key}` is already the key of `{holder}`: give that command another key first")]
    KeyTaken {
        /// The key.
        key: String,
        /// The command that has it.
        holder: String,
    },
}

impl Classify for RuntimeError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::UnknownApp(_)
            | Self::NoSignIn
            | Self::NoPublishing
            | Self::UnknownRole(_)
            | Self::NoWorkspace(_)
            | Self::NoCommand(_)
            | Self::NoSetting { .. }
            | Self::UnknownSetting(_)
            | Self::NoInterceptor { .. } => ErrorCode::NotFound,
            Self::Unsettled
            | Self::NothingToSave
            | Self::CannotSnap
            | Self::NoRoom
            | Self::FixedSize
            | Self::RunsAlready(_)
            | Self::JoinedAgain
            | Self::SharedFrame
            | Self::KeyTaken { .. } => ErrorCode::Conflict,
            Self::AnotherUser(_) => ErrorCode::Unauthenticated,
            Self::Auth(error) => error.code(),
            Self::Core(error) => error.code(),
            Self::Store(error) => error.code(),
            Self::Window(error) => error.code(),
            Self::NotStarted(_, why) => why.code,
            Self::Host(_)
            | Self::Headless
            | Self::NoNatives
            | Self::NativeWindow
            | Self::NoSnapping
            | Self::NoTabs
            | Self::Starting
            | Self::NeverOpened
            | Self::NotRunning(_)
            | Self::AgentLeft
            | Self::NotJoined
            | Self::NotHandled { .. } => ErrorCode::Unavailable,
            Self::Agent(rejection) => rejection.code(),
            Self::Denied(denied) => denied.code(),
            Self::Refused(refusal) => refusal.code(),
            Self::NotAnApp(_)
            | Self::NotTheHolder { .. }
            | Self::NotOwnCommand { .. }
            | Self::NotDev
            | Self::NotAnAgent(_)
            | Self::Locked(_) => ErrorCode::PermissionDenied,
            Self::BadCall(_)
            | Self::Route(_)
            | Self::NoWindows(_)
            | Self::JoinsNever(_)
            | Self::NothingToRead => ErrorCode::InvalidInput,
            Self::OpenTimeout | Self::Unread => ErrorCode::Timeout,
            Self::Theme(_) => ErrorCode::Internal,
        }
    }

    fn details(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut details = serde_json::Map::new();
        match self {
            Self::Refused(refusal) => details = refusal.details(),
            Self::Locked(_) => drop(details.insert("lockedBy".to_owned(), "policy".into())),
            Self::KeyTaken { holder, .. } => {
                drop(details.insert("command".to_owned(), holder.as_str().into()));
            }
            _ => {}
        }
        details
    }
}

/// The public form of any classified error: its code, its message cut to
/// [`Limit::ErrorMessageChars`] characters, and its details. Every error that crosses a boundary
/// goes through here.
pub fn to_platform_error(error: &(impl Classify + Display)) -> PlatformError {
    PlatformError {
        code: error.code(),
        message: Limit::ErrorMessageChars.cut(&error.to_string()),
        details: error.details(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An error whose message is `len` characters long.
    struct Long(usize);

    impl Display for Long {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str(&"é".repeat(self.0))
        }
    }

    impl Classify for Long {
        fn code(&self) -> ErrorCode {
            ErrorCode::Internal
        }
    }

    #[test]
    fn errors_keep_their_code_and_message() {
        let error = RuntimeError::UnknownApp(AppId::parse("chart").unwrap());
        let public = to_platform_error(&error);
        assert_eq!(public.code, ErrorCode::NotFound);
        assert_eq!(public.message, "the desk has no app `chart`");
    }

    #[test]
    fn a_locked_setting_says_policy_locks_it() {
        let locked = RuntimeError::Locked("qordia.desk.themeMode".to_owned());
        let public = to_platform_error(&locked);
        assert_eq!(public.code, ErrorCode::PermissionDenied);
        assert_eq!(public.details["lockedBy"], "policy");
        let other = to_platform_error(&RuntimeError::NotDev);
        assert!(other.details.is_empty(), "{:?}", other.details);
    }

    #[test]
    fn the_schema_documents_the_same_limit() {
        let schema = include_str!("../../../schemas/error.v1.json");
        let documented = format!("at most {} characters", Limit::ErrorMessageChars.max());
        assert!(
            schema.contains(&documented),
            "schemas/error.v1.json must say {documented:?}"
        );
    }

    #[test]
    fn messages_are_cut_at_the_character_limit() {
        let max = Limit::ErrorMessageChars.max();
        assert_eq!(to_platform_error(&Long(max)).message.chars().count(), max);
        let cut = to_platform_error(&Long(max + 1));
        assert_eq!(
            (cut.code, cut.message.chars().count()),
            (ErrorCode::Internal, max)
        );
    }
}
