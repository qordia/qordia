//! Crash dumps: minidumps of the runtime's processes, kept on the computer and sent only where
//! machine policy says (`CrashReportUrl`).

use std::path::PathBuf;

/// What crashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crashed {
    /// The runtime's own process.
    Runtime,
    /// One of the processes of its webviews.
    Webview,
}

impl Crashed {
    /// Every kind of crash.
    pub const ALL: [Self; 2] = [Self::Runtime, Self::Webview];

    /// Its name, as a report's process type and the start of its dump's file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Runtime => "runtime",
            Self::Webview => "webview",
        }
    }
}

/// Why the runtime was started again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeFailure {
    /// It crashed.
    Crashed,
    /// Its event loop did not answer, so it was ended.
    Hung,
}

impl RuntimeFailure {
    /// Every one.
    pub const ALL: [Self; 2] = [Self::Crashed, Self::Hung];

    /// Its name, for the process that is started again.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Crashed => "crashed",
            Self::Hung => "hung",
        }
    }

    /// What a record says of it.
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::Crashed => "the runtime crashed",
            Self::Hung => "the runtime did not respond for a minute",
        }
    }
}

/// A minidump kept on this computer.
#[derive(Debug)]
pub struct Minidump {
    /// Its file.
    pub file: PathBuf,
    /// What crashed.
    pub of: Crashed,
}
