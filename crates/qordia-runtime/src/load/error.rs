//! Why loading failed.

use core::fmt;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::Duration;

use qordia_core::{Classify, ErrorCode};
use qordia_manifest::{ManifestError, NetworkRefusal};
use qordia_policy::PolicyError;
use qordia_strings::StringsError;
use qordia_theme::ThemeError;
use url::Url;

/// Why a fetch failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    /// The connection or request failed.
    #[error("the request failed: {0}")]
    Failed(String),
    /// The server answered with an error status.
    #[error("the server answered with status {0}")]
    Status(u16),
    /// No complete answer in time.
    #[error("no answer within {0:?}")]
    Timeout(Duration),
    /// The body is larger than allowed.
    #[error("the response is larger than {0} bytes")]
    TooLarge(usize),
    /// The URL may not be loaded.
    #[error(transparent)]
    NotAllowed(#[from] NetworkRefusal),
    /// A redirect to a URL that may not be loaded, or too many redirects.
    #[error("refused redirect: {0}")]
    Redirect(String),
}

/// What a desk loads from a package of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    /// One of its modules.
    Module,
    /// Its theme.
    Theme,
    /// One of its string packages.
    Strings,
}

impl fmt::Display for Package {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Module => "module",
            Self::Theme => "theme",
            Self::Strings => "string package",
        })
    }
}

/// Why the manifest could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The file could not be read.
    #[error("cannot read {}: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// The I/O error.
        source: std::io::Error,
    },
    /// The URL could not be fetched.
    #[error("cannot fetch {url}: {source}")]
    Fetch {
        /// The URL.
        url: Url,
        /// Why.
        source: FetchError,
    },
    /// The file or response is larger than allowed.
    #[error("{location} is larger than {max} bytes")]
    TooLarge {
        /// Where it came from.
        location: Url,
        /// The cap.
        max: usize,
    },
    /// A module's npm package is not installed where the desk can find it, nor one of the
    /// runtime's own.
    #[error(
        "`{name}` is not in a node_modules folder above the desk's manifest, nor one of the runtime's own modules; a desk from a URL lists its other modules by URL"
    )]
    NoPackage {
        /// The package.
        name: String,
    },
    /// The manifest was read but is not valid.
    #[error("invalid manifest {location}\n{source}")]
    Invalid {
        /// Where it came from.
        location: String,
        /// Every problem found.
        source: ManifestError,
    },
    /// Machine policy does not let the desk open.
    #[error(transparent)]
    Refused(#[from] PolicyError),
    /// Machine policy does not let a module or the theme load.
    #[error("the {package} at {location} may not run: {source}")]
    PackageRefused {
        /// What it is.
        package: Package,
        /// Its folder.
        location: String,
        /// Why.
        source: PolicyError,
    },
    /// A package's `.tgz` does not match the integrity that pins it.
    #[error("{location} is not the {package} the desk pins: it does not match its integrity")]
    Tampered {
        /// What it is.
        package: Package,
        /// The `.tgz`.
        location: Url,
    },
    /// A package's `.tgz` could not be unpacked.
    #[error("cannot unpack the {package} {location}: {reason}")]
    Unpack {
        /// What it is.
        package: Package,
        /// The `.tgz`.
        location: Url,
        /// Why.
        reason: String,
    },
    /// The team's defaults were read but are not valid.
    #[error("invalid team defaults {location}\n{source}")]
    Team {
        /// Where they came from.
        location: Url,
        /// Every problem found.
        source: ManifestError,
    },
    /// The team's defaults do not match the integrity that pins them.
    #[error("{location} are not the team defaults the desk pins: they do not match its integrity")]
    TeamTampered {
        /// Where they came from.
        location: Url,
    },
    /// The desk's theme was read but is not valid, or not for this runtime.
    #[error("invalid theme {location}\n{source}")]
    Theme {
        /// Where it came from.
        location: String,
        /// Every problem found.
        source: ThemeError,
    },
    /// A string package was read but is not valid, or not for this runtime.
    #[error("invalid string package {location}\n{source}")]
    Strings {
        /// Where it came from.
        location: String,
        /// Every problem found.
        source: StringsError,
    },
    /// A theme or string package is named by a folder that is not on this computer.
    #[error(
        "the {package} at {location} is not in a folder of this computer: install it beside the manifest, or pin its .tgz with `integrity`"
    )]
    NotLocal {
        /// What it is.
        package: Package,
        /// Where the manifest names it.
        location: String,
    },
}

impl Classify for FetchError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Status(404 | 410) => ErrorCode::NotFound,
            Self::Status(401) => ErrorCode::Unauthenticated,
            Self::Status(403) | Self::NotAllowed(_) | Self::Redirect(_) => {
                ErrorCode::PermissionDenied
            }
            Self::Status(_) | Self::Failed(_) => ErrorCode::Unavailable,
            Self::Timeout(_) => ErrorCode::Timeout,
            Self::TooLarge(_) => ErrorCode::LimitExceeded,
        }
    }
}

impl Classify for LoadError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Read { source, .. } if source.kind() == ErrorKind::NotFound => {
                ErrorCode::NotFound
            }
            Self::NoPackage { .. } => ErrorCode::NotFound,
            Self::Read { .. } => ErrorCode::Unavailable,
            Self::Fetch { source, .. } => source.code(),
            Self::TooLarge { .. } => ErrorCode::LimitExceeded,
            Self::Invalid { .. }
            | Self::Tampered { .. }
            | Self::Unpack { .. }
            | Self::Team { .. }
            | Self::TeamTampered { .. }
            | Self::Theme { .. }
            | Self::Strings { .. }
            | Self::NotLocal { .. } => ErrorCode::InvalidInput,
            Self::Refused(error) | Self::PackageRefused { source: error, .. } => error.code(),
        }
    }
}
