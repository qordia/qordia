//! `Fleet` on Postgres: the admin service's installations.

use std::error::Error;

use qordia_audit::{Fleet, FleetError, Heartbeat, Installation};
use qordia_core::{Timestamp, describe};
use qordia_types::fleet_v1::FleetGroup;

use crate::{Manager, pool};
use r2d2_postgres::r2d2::{Pool, PooledConnection};

/// The fleet in a Postgres database, which may be the state service's too.
pub struct PostgresFleet(Pool<Manager>);

impl PostgresFleet {
    /// The fleet in the database at `url`, such as `postgres://user:password@host/database`.
    ///
    /// # Errors
    ///
    /// [`FleetError`] when the database cannot be reached, or the table not made.
    pub fn open(url: &str) -> Result<Self, FleetError> {
        let fleet = Self(pool(url).map_err(|error| FleetError(describe(&*error)))?);
        let made = fleet
            .connection()?
            .batch_execute(include_str!("fleet/tables.sql"));
        made.map_err(failed)?;
        Ok(fleet)
    }

    fn connection(&self) -> Result<PooledConnection<Manager>, FleetError> {
        self.0.get().map_err(failed)
    }
}

impl Fleet for PostgresFleet {
    fn keep(&self, heard: &[Installation], at: Timestamp) -> Result<(), FleetError> {
        let mut connection = self.connection()?;
        let seen = at.as_signed_millis();
        for Installation { desk, id, runs } in heard {
            let sql = include_str!("fleet/keep.sql");
            let Heartbeat {
                version,
                webview,
                os,
                channel,
                ring,
            } = runs;
            let row =
                connection.execute(sql, &[desk, id, &seen, version, webview, os, channel, ring]);
            row.map_err(failed)?;
        }
        Ok(())
    }

    fn groups(
        &self,
        desk: &str,
        since: Timestamp,
        lately: Timestamp,
    ) -> Result<Vec<FleetGroup>, FleetError> {
        let sql = include_str!("fleet/groups.sql");
        let mut connection = self.connection()?;
        let (since, lately) = (since.as_signed_millis(), lately.as_signed_millis());
        let rows = connection.query(sql, &[&desk, &since, &lately]);
        let group = |row: &r2d2_postgres::postgres::Row| FleetGroup {
            version: row.get(0),
            webview: row.get(1),
            os: row.get(2),
            channel: row.get(3),
            ring: row.get(4),
            installations: row.get(5),
            running: row.get(6),
        };
        Ok(rows.map_err(failed)?.iter().map(group).collect())
    }

    fn forget(&self, since: Timestamp) -> Result<(), FleetError> {
        let mut connection = self.connection()?;
        let since = since.as_signed_millis();
        let gone = connection.execute(include_str!("fleet/forget.sql"), &[&since]);
        gone.map_err(failed)?;
        Ok(())
    }
}

fn failed(error: impl Error + 'static) -> FleetError {
    FleetError(describe(&error))
}

#[cfg(test)]
mod tests {
    use qordia_audit::fakes::check_fleet;

    use super::*;

    /// Needs a database, as the test of the documents does.
    #[test]
    #[ignore = "needs a Postgres database"]
    fn a_database_keeps_a_fleet() {
        let url = std::env::var("QORDIA_TEST_DATABASE").unwrap();
        let fleet = PostgresFleet::open(&url).unwrap();
        let mut connection = fleet.connection().unwrap();
        connection
            .batch_execute("DELETE FROM installations")
            .unwrap();
        check_fleet(&PostgresFleet::open(&url).unwrap()).unwrap();
    }
}
