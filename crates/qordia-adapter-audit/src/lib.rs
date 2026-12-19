//! The audit file and the log of a desk's runtime, who and where its records come from, what its
//! processes use and which installation it is, for metrics, the dumps its crashes leave, and the
//! diagnostics zip.
//!
//! Adapter crate: implements ports and holds no business rules.
#![forbid(unsafe_code)]

mod crashes;
mod diagnostics;
mod file;
mod installation;
mod local;
mod log;
mod logging;
mod origin;
mod processes;
mod rotating;
#[cfg(windows)]
mod watchdog;

pub use crashes::{CrashWatch, Crashes, run_crash_watcher, sent, watch_for_crashes};
pub use diagnostics::{Diagnostics, write_diagnostics};
pub use file::AuditFile;
pub use installation::installation;
pub use local::LocalFolder;
pub use log::LogFile;
pub use logging::start_logging;
pub use origin::{origin, os};
pub use processes::Processes;
#[cfg(windows)]
pub use watchdog::{BEAT, Watched, restarted, run_watcher, watch};
