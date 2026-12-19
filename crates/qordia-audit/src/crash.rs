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

/// The exit code of a Rust panic.
pub const PANIC_EXIT: u32 = 101;
/// The first of the exit codes with which Windows ends a program for what it did.
const FATAL: u32 = 0xC000_0000;
/// The one of those that is no fault: Ctrl and C in a console.
const CONTROL_C: u32 = 0xC000_013A;
/// What another program ends a process with on Windows, as `Stop-Process` and `Process.Kill` do.
const KILLED: u32 = u32::MAX;

/// How a program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// With this exit code, as Windows gives it.
    Code(u32),
    /// By this signal, on macOS and Linux.
    Signal(i32),
}

impl Exit {
    /// Whether it crashed: it panicked, or the system ended it for what it did. Not when it ended
    /// as asked: by Ctrl and C, by another program, or as its terminal closed.
    #[must_use]
    pub const fn is_crash(self) -> bool {
        match self {
            Self::Code(code) => {
                code == PANIC_EXIT || (code >= FATAL && code != CONTROL_C && code != KILLED)
            }
            // SIGHUP, SIGINT, SIGKILL and SIGTERM, the same on macOS and Linux.
            Self::Signal(signal) => !matches!(signal, 1 | 2 | 9 | 15),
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

#[cfg(test)]
mod tests {
    use super::Exit;

    #[test]
    fn only_what_a_crash_ends_with_is_a_crash() {
        // On Windows, reading memory that is not its own, a stack overflow, and `abort`; then a
        // panic, anywhere; then on macOS and Linux, reading memory that is not its own, `abort`,
        // and a bus error on macOS.
        let crashes = [0xC000_0005, 0xC000_00FD, 0xC000_0409, 101].map(Exit::Code);
        for exit in crashes.into_iter().chain([11, 6, 10].map(Exit::Signal)) {
            assert!(exit.is_crash(), "{exit:?}");
        }
        // In order, a failure it told of or Task Manager, as Windows shuts down, Ctrl and C, and
        // `Stop-Process`; then the terminal closing, Ctrl and C, `kill -9` and `kill`.
        let asked = [0, 1, 0x4001_0004, 0xC000_013A, 0xFFFF_FFFF].map(Exit::Code);
        for exit in asked.into_iter().chain([1, 2, 9, 15].map(Exit::Signal)) {
            assert!(!exit.is_crash(), "{exit:?}");
        }
    }
}
