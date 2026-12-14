//! The admin service: a company's signed desks and the files they name, their apps as FDC3 app
//! directories, and how many installations run which version (ADR 0015).
//!
//! Composition root. `docs/admin-service.md` says how to run it.
#![forbid(unsafe_code)]

mod api;
mod desks;
mod directory;
mod refusal;
#[cfg(test)]
mod tests;

use std::env;
use std::error::Error;
use std::fs;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use qordia_adapter_http::{Access, FETCH_TIMEOUT, HttpFetch, Network, SystemClock, run_service};
use qordia_adapter_postgres::PostgresFleet;
use qordia_audit::Fleet;
use qordia_core::Clock;
use tokio::net::TcpListener;

use api::{Heartbeats, KEPT, Service};
use desks::Desks;

/// How often installations that no longer count are forgotten.
const TIDY: Duration = Duration::from_hours(24);

fn main() -> ExitCode {
    run_service(serve)
}

fn serve() -> Result<(), Box<dyn Error>> {
    let optional = |name| env::var(name).ok().filter(|value| !value.is_empty());
    let setting = |name| optional(name).ok_or_else(|| format!("{name} is not set"));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    // Opened outside the tasks, as the Postgres client may not block one.
    let fleet = optional("QORDIA_INGEST_TOKEN").map(|token| {
        let store = PostgresFleet::open(&setting("DATABASE_URL")?)?;
        Ok::<_, Box<dyn Error>>(Heartbeats {
            store: Arc::new(store),
            token,
        })
    });
    let fleet = fleet.transpose()?;
    let keys = fs::read_to_string(setting("QORDIA_SIGNING_KEYS")?)?;
    let url = setting("QORDIA_PUBLIC_URL")?.parse()?;
    let fetch = HttpFetch::new(&Network::new(&[], &[])?, FETCH_TIMEOUT)?;
    let (issuer, audience) = (setting("QORDIA_ISSUER")?, setting("QORDIA_AUDIENCE")?);
    let access = Access::new(issuer, audience, fetch, Arc::clone(&clock));
    let store = fleet.as_ref().map(|fleet| Arc::clone(&fleet.store));
    let service = api::router(Service {
        desks: Desks::new(setting("QORDIA_DESKS")?.into(), &url, &keys)?,
        access: Arc::new(access),
        clock: Arc::clone(&clock),
        fleet,
    });
    let listen = setting("QORDIA_LISTEN")?;
    tokio::runtime::Runtime::new()?.block_on(async {
        if let Some(store) = store {
            tokio::spawn(tidy(store, clock));
        }
        let listener = TcpListener::bind(&listen).await?;
        tracing::info!("listening on {listen}");
        axum::serve(listener, service).await
    })?;
    Ok(())
}

/// Forgets the installations of `fleet` that no longer count, now and each [`TIDY`].
async fn tidy(fleet: Arc<dyn Fleet>, clock: Arc<dyn Clock>) {
    let mut days = tokio::time::interval(TIDY);
    loop {
        days.tick().await;
        let (fleet, since) = (Arc::clone(&fleet), clock.now().saturating_sub(KEPT));
        let done = tokio::task::spawn_blocking(move || fleet.forget(since)).await;
        if let Ok(Err(error)) = done {
            tracing::warn!(%error, "installations that no longer run are still kept");
        }
    }
}
