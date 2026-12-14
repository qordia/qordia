//! How Qordia's own services run.

use std::env;
use std::error::Error;
use std::io;
use std::process::ExitCode;

use qordia_core::{Clean, describe};

/// Runs a service, whose log goes to stderr without the secrets in it, until `serve` ends. If it
/// fails, the log says why.
pub fn run_service(serve: fn() -> Result<(), Box<dyn Error>>) -> ExitCode {
    let log = tracing_subscriber::fmt().with_writer(|| Clean(io::stderr()));
    log.init();
    if let Err(error) = serve() {
        tracing::error!("{}", describe(&*error));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The setting `name`, an environment variable.
///
/// # Errors
///
/// When it is not set, or is empty.
pub fn setting(name: &str) -> Result<String, String> {
    optional_setting(name).ok_or_else(|| format!("{name} is not set"))
}

/// The same for one that the service runs without.
#[must_use]
pub fn optional_setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}
