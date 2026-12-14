//! The reference state service: the protocol in `schemas/state-api.yaml` over Postgres. The desk
//! decides which edit wins, so the service shares only the keys, limits and stores of
//! `qordia-workspace`.
//!
//! Composition root. `docs/state-service.md` says how to run it.
#![forbid(unsafe_code)]

mod api;
mod audit;
mod changes;
mod desks;
mod refusal;
mod seen;
#[cfg(test)]
mod tests;

use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use qordia_adapter_http::{Access, FETCH_TIMEOUT, HttpFetch, Network, SystemClock, run_service};
use qordia_adapter_postgres::PostgresStore;
use tokio::net::TcpListener;

use audit::{Records, to_stdout};
use desks::Desks;

fn main() -> ExitCode {
    run_service(serve)
}

fn serve() -> Result<(), Box<dyn Error>> {
    let setting = |name| env::var(name).map_err(|_| format!("{name} is not set"));
    // Opened and dropped outside the tasks, as the Postgres client may not block one.
    let store = Arc::new(PostgresStore::open(&setting("DATABASE_URL")?)?);
    let clock = Arc::new(SystemClock);
    let issuer = setting("QORDIA_ISSUER")?;
    let desks = env::var_os("QORDIA_DESKS").filter(|folder| !folder.is_empty());
    let desks = desks.map(|folder| Desks::read(Path::new(&folder), &issuer));
    let desks = desks.transpose()?.unwrap_or_default();
    let records = Records::new(issuer.clone(), clock.clone(), to_stdout()?);
    let fetch = HttpFetch::new(&Network::new(&[], &[])?, FETCH_TIMEOUT)?;
    let access = Access::new(issuer, setting("QORDIA_AUDIENCE")?, fetch, clock.clone());
    let service = api::router(store.id()?, store.clone(), access, desks, records, clock);
    let listen = setting("QORDIA_LISTEN")?;
    tokio::runtime::Runtime::new()?.block_on(async {
        let listener = TcpListener::bind(&listen).await?;
        tracing::info!("listening on {listen}");
        axum::serve(listener, service).await
    })?;
    Ok(())
}
