//! What happened, typed. Only a reason is free text.

use qordia_core::{AppId, ErrorCode, InstanceId, Timestamp};
use qordia_manifest::ModuleSource;
use qordia_types::audit_event_v1::{AuditPolicy, AuditType};
use qordia_types::state_v1::{DocumentKind, DocumentScope};
use url::Url;

use crate::RuntimeFailure;
use crate::agents::AgentEvent;

/// Why a window that should stay out of captures does not.
const UNPROTECTED: &str = "this system cannot keep the window out of screenshots and recordings";
/// Why an extension stays stopped.
const STOPPED: &str = "it failed too often, so the desk does not start it again";

/// An app's instance or a module: what a refused call came from, or whose a window is.
#[derive(Clone, Copy, Debug)]
pub enum Caller<'a> {
    /// An app's instance.
    App(&'a AppId, &'a InstanceId),
    /// A module, by its id.
    Module(&'a str),
}

impl<'a> Caller<'a> {
    /// The id of its app or module.
    #[must_use]
    pub fn id(self) -> &'a str {
        match self {
            Self::App(app, _) => app.as_str(),
            Self::Module(id) => id,
        }
    }
}

/// Why something failed: what kind of failure, and Qordia's explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure<'a> {
    /// What kind.
    pub code: ErrorCode,
    /// Why, which may hold secrets: the record has them redacted.
    pub reason: &'a str,
}

/// A document's place in a storage service.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    /// Whose documents.
    pub scope: DocumentScope,
    /// What kind.
    pub kind: DocumentKind,
    /// The role it is for, if it is the team's and not for everyone.
    pub role: Option<&'a str>,
    /// The document's key.
    pub key: &'a str,
}

/// Something Qordia did that IT may have to account for.
#[derive(Clone, Debug)]
pub enum Event<'a> {
    /// The machine policy the runtime started with, or, with `refused`, why it would not start.
    PolicyApplied {
        /// The settings set, as `qordia_policy::Policies::audit` gives them.
        policy: &'a AuditPolicy,
        /// Why policy stopped the runtime, if it did.
        refused: Option<Failure<'a>>,
    },
    /// The desk's manifest was loaded, and checked against its signature if it had one.
    ManifestLoaded {
        /// Where from.
        url: &'a Url,
        /// The `kid` of the key that signed it.
        signed_by: Option<&'a str>,
        /// When its server last gave it, if this was a copy, as the server does not answer.
        kept_at: Option<Timestamp>,
    },
    /// The desk's manifest was refused, by policy or because it is not valid.
    ManifestRejected {
        /// Where from, when that was known.
        url: Option<&'a Url>,
        /// Why.
        why: Failure<'a>,
    },
    /// A module was loaded.
    ModuleLoaded {
        /// Its id.
        id: &'a str,
        /// Its version.
        version: &'a str,
        /// Where the desk lists it.
        from: &'a ModuleSource,
    },
    /// A module was refused.
    ModuleRejected {
        /// Its id, once its manifest was read.
        id: Option<&'a str>,
        /// Where the desk lists it.
        from: &'a ModuleSource,
        /// Why.
        why: Failure<'a>,
    },
    /// The theme package the desk's manifest names was loaded.
    ThemeLoaded {
        /// Its id.
        id: &'a str,
        /// Its version.
        version: &'a str,
        /// Where the desk lists it.
        from: &'a ModuleSource,
    },
    /// The desk's theme was refused, so the desk shows Qordia's default: the package its manifest
    /// names, or the manifest's own tokens over it.
    ThemeRejected {
        /// The package's id, once its manifest was read.
        id: Option<&'a str>,
        /// Where the desk lists the package, if it names one.
        from: Option<&'a ModuleSource>,
        /// Why.
        why: Failure<'a>,
    },
    /// A string package the desk's manifest lists was loaded.
    StringsLoaded {
        /// Its id.
        id: &'a str,
        /// Its version.
        version: &'a str,
        /// Where the desk lists it.
        from: &'a ModuleSource,
    },
    /// A string package the desk's manifest lists was refused, so the desk does without its
    /// strings.
    StringsRejected {
        /// Its id, once its manifest was read.
        id: Option<&'a str>,
        /// Where the desk lists it.
        from: &'a ModuleSource,
        /// Why.
        why: Failure<'a>,
    },
    /// The team's defaults the desk's manifest names were loaded.
    TeamLoaded {
        /// Where from.
        url: &'a Url,
    },
    /// The team's defaults were refused, so the desk does without them.
    TeamRejected {
        /// Where the desk's manifest says they are.
        url: &'a Url,
        /// Why.
        why: Failure<'a>,
    },
    /// The user signed in: who is the desk's [`Context`](crate::Context).
    SignedIn,
    /// The user signed out.
    SignedOut,
    /// The session locked, waiting for the user to sign in again.
    SessionLocked,
    /// The session expired.
    SessionExpired,
    /// A call was refused, as its caller lacks the permission it needs.
    PermissionDenied {
        /// Who called.
        caller: Caller<'a>,
        /// The call.
        command: &'a str,
        /// The permission it needs, when one would allow it.
        needs: Option<&'a str>,
        /// Why.
        reason: &'a str,
    },
    /// An agent did something, or policy left it out.
    Agent(AgentEvent<'a>),
    /// An app's instance started, from the program at this path if it is a native app.
    AppLaunched(&'a AppId, &'a InstanceId, Option<&'a str>),
    /// An app's instance closed, with its program likewise.
    AppClosed(&'a AppId, &'a InstanceId, Option<&'a str>),
    /// The program of a native app, at this path as far as it was found, did not start.
    AppRejected(&'a AppId, &'a str, Failure<'a>),
    /// A window opened that should stay out of captures, on a system that cannot keep it out.
    WindowUnprotected(Caller<'a>),
    /// The page in a window failed.
    PageFailed {
        /// Whose window.
        whose: Caller<'a>,
        /// How.
        reason: &'a str,
    },
    /// The runtime started again by itself, after it failed.
    RuntimeRestarted(RuntimeFailure),
    /// A program joined the desk over its bridge: an instance of an app, or an extension.
    BridgeConnected(Caller<'a>),
    /// A bridge client was refused.
    BridgeRejected {
        /// The app it claimed to be, if any.
        app: Option<&'a AppId>,
        /// Why.
        why: Failure<'a>,
    },
    /// The program of an extension failed. The runtime starts it again, unless it failed too often.
    ExtensionFailed {
        /// The extension's id.
        id: &'a str,
        /// How.
        reason: &'a str,
    },
    /// The extension with this id failed too often, and the runtime does not start it again.
    ExtensionStopped(&'a str),
    /// A team workspace was published.
    WorkspacePublished {
        /// Its name.
        name: &'a str,
        /// The role it is for, if it is not for everyone.
        role: Option<&'a str>,
    },
    /// The runtime was updated.
    UpdateApplied {
        /// The version that ran.
        from: &'a str,
        /// The version it runs now.
        to: &'a str,
    },
    /// A runtime update was refused.
    UpdateRejected {
        /// The version that runs.
        from: &'a str,
        /// The version offered.
        to: &'a str,
        /// Why.
        why: Failure<'a>,
    },
    /// A storage service wrote a document.
    StorageWritten(Place<'a>),
    /// A storage service deleted a document.
    StorageDeleted(Place<'a>),
    /// A storage service refused a request. It gives no reason, which only Qordia's runtime can
    /// redact.
    StorageRefused {
        /// The place asked for, if the request names one.
        place: Option<Place<'a>>,
        /// What kind of refusal.
        code: ErrorCode,
    },
}

impl Event<'_> {
    /// Its type.
    #[must_use]
    pub const fn kind(&self) -> AuditType {
        match self {
            Self::PolicyApplied { .. } => AuditType::PolicyApplied,
            Self::ManifestLoaded { .. } => AuditType::ManifestLoaded,
            Self::ManifestRejected { .. } => AuditType::ManifestRejected,
            Self::ModuleLoaded { .. } => AuditType::ModuleLoaded,
            Self::ModuleRejected { .. } => AuditType::ModuleRejected,
            Self::ThemeLoaded { .. } => AuditType::ThemeLoaded,
            Self::ThemeRejected { .. } => AuditType::ThemeRejected,
            Self::StringsLoaded { .. } => AuditType::StringsLoaded,
            Self::StringsRejected { .. } => AuditType::StringsRejected,
            Self::TeamLoaded { .. } => AuditType::TeamLoaded,
            Self::TeamRejected { .. } => AuditType::TeamRejected,
            Self::SignedIn => AuditType::AuthSignIn,
            Self::SignedOut => AuditType::AuthSignOut,
            Self::SessionLocked => AuditType::AuthSessionLocked,
            Self::SessionExpired => AuditType::AuthSessionExpired,
            Self::PermissionDenied { .. } => AuditType::PermissionDenied,
            Self::Agent(event) => event.kind(),
            Self::AppLaunched(..) => AuditType::AppLaunched,
            Self::AppClosed(..) => AuditType::AppClosed,
            Self::AppRejected(..) => AuditType::AppRejected,
            Self::WindowUnprotected(_) => AuditType::WindowUnprotected,
            Self::PageFailed { .. } => AuditType::PageFailed,
            Self::RuntimeRestarted(_) => AuditType::RuntimeRestarted,
            Self::BridgeConnected(_) => AuditType::BridgeConnected,
            Self::BridgeRejected { .. } => AuditType::BridgeRejected,
            Self::ExtensionFailed { .. } => AuditType::ExtensionFailed,
            Self::ExtensionStopped(_) => AuditType::ExtensionStopped,
            Self::WorkspacePublished { .. } => AuditType::WorkspacePublished,
            Self::UpdateApplied { .. } => AuditType::UpdateApplied,
            Self::UpdateRejected { .. } => AuditType::UpdateRejected,
            Self::StorageWritten(_) => AuditType::StorageWritten,
            Self::StorageDeleted(_) => AuditType::StorageDeleted,
            Self::StorageRefused { .. } => AuditType::StorageRefused,
        }
    }

    /// What kind of failure it was, and why, if it failed.
    #[must_use]
    pub const fn failure(&self) -> Option<(ErrorCode, Option<&str>)> {
        match *self {
            Self::PolicyApplied {
                refused: Some(why), ..
            }
            | Self::ManifestRejected { why, .. }
            | Self::ModuleRejected { why, .. }
            | Self::ThemeRejected { why, .. }
            | Self::StringsRejected { why, .. }
            | Self::TeamRejected { why, .. }
            | Self::AppRejected(_, _, why)
            | Self::BridgeRejected { why, .. }
            | Self::UpdateRejected { why, .. } => Some((why.code, Some(why.reason))),
            Self::PermissionDenied { reason, .. } => {
                Some((ErrorCode::PermissionDenied, Some(reason)))
            }
            Self::WindowUnprotected(_) => Some((ErrorCode::Unavailable, Some(UNPROTECTED))),
            Self::ExtensionStopped(_) => Some((ErrorCode::Unavailable, Some(STOPPED))),
            Self::PageFailed { reason, .. } | Self::ExtensionFailed { reason, .. } => {
                Some((ErrorCode::Unavailable, Some(reason)))
            }
            Self::RuntimeRestarted(after) => Some((ErrorCode::Unavailable, Some(after.reason()))),
            Self::StorageRefused { code, .. } => Some((code, None)),
            Self::Agent(event) => event.failure(),
            Self::PolicyApplied { refused: None, .. }
            | Self::ManifestLoaded { .. }
            | Self::ModuleLoaded { .. }
            | Self::ThemeLoaded { .. }
            | Self::StringsLoaded { .. }
            | Self::TeamLoaded { .. }
            | Self::SignedIn
            | Self::SignedOut
            | Self::SessionLocked
            | Self::SessionExpired
            | Self::AppLaunched(..)
            | Self::AppClosed(..)
            | Self::BridgeConnected(_)
            | Self::WorkspacePublished { .. }
            | Self::UpdateApplied { .. }
            | Self::StorageWritten(_)
            | Self::StorageDeleted(_) => None,
        }
    }

    /// What makes records of its type the same, for counting repeats: what it is about, and for a
    /// refused call, the call. A bridge client that was refused is not trusted to say what it is.
    pub(crate) fn sameness(&self) -> (&str, &str) {
        match *self {
            Self::PermissionDenied {
                caller, command, ..
            } => (caller.id(), command),
            Self::WindowUnprotected(whose)
            | Self::PageFailed { whose, .. }
            | Self::BridgeConnected(whose) => (whose.id(), ""),
            Self::AppLaunched(app, ..) | Self::AppClosed(app, ..) | Self::AppRejected(app, ..) => {
                (app.as_str(), "")
            }
            Self::Agent(event) => event.sameness(),
            Self::ModuleLoaded { id, .. }
            | Self::ExtensionFailed { id, .. }
            | Self::ExtensionStopped(id)
            | Self::ModuleRejected { id: Some(id), .. }
            | Self::ThemeLoaded { id, .. }
            | Self::ThemeRejected { id: Some(id), .. }
            | Self::StringsLoaded { id, .. }
            | Self::StringsRejected { id: Some(id), .. } => (id, ""),
            // A package whose manifest was not read is the one listed at `from`.
            Self::ModuleRejected { id: None, from, .. }
            | Self::StringsRejected { id: None, from, .. }
            | Self::ThemeRejected {
                id: None,
                from: Some(from),
                ..
            } => (listed(from), ""),
            Self::WorkspacePublished { name, role } => (name, role.unwrap_or_default()),
            Self::TeamLoaded { url } | Self::TeamRejected { url, .. } => (url.as_str(), ""),
            Self::StorageWritten(place)
            | Self::StorageDeleted(place)
            | Self::StorageRefused {
                place: Some(place), ..
            } => (place.key, ""),
            Self::PolicyApplied { .. }
            | Self::ManifestLoaded { .. }
            | Self::ManifestRejected { .. }
            | Self::SignedIn
            | Self::SignedOut
            | Self::SessionLocked
            | Self::SessionExpired
            | Self::RuntimeRestarted(_)
            | Self::BridgeRejected { .. }
            | Self::UpdateApplied { .. }
            | Self::UpdateRejected { .. }
            | Self::ThemeRejected {
                id: None,
                from: None,
                ..
            }
            | Self::StorageRefused { place: None, .. } => ("", ""),
        }
    }
}

/// The package or URL the desk lists a module as.
fn listed(from: &ModuleSource) -> &str {
    match from {
        ModuleSource::Package(name) => name,
        ModuleSource::Folder(url) | ModuleSource::Remote(url) => url.as_str(),
        ModuleSource::Pinned { tarball, .. } => tarball.as_str(),
    }
}
