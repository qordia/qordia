//! `StateStore` on a SQLite file that SQLCipher encrypts: the desk's own copy of its documents.
//!
//! Adapter crate: implements ports and holds no business rules.
#![forbid(unsafe_code)]
// OpenSSL's library names debug files that its build does not keep.
#![cfg_attr(all(windows, test), allow(linker_messages))]

mod file;

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use qordia_auth::SecretString;
use qordia_core::lock;
use qordia_types::state_v1::StateDocument;
use qordia_workspace::{Etag, Expected, Key, Page, Place, StateStore, StoreError, Stored, encode};
use rusqlite::{Connection, OptionalExtension, Row, params};

/// How long a write waits for another program that has the file, such as a virus scanner.
const BUSY: Duration = Duration::from_secs(5);

/// Creates the table. A document's `etag` is random, so no two versions share one.
const TABLE: &str = "
    CREATE TABLE IF NOT EXISTS documents (
        place TEXT NOT NULL,
        key TEXT NOT NULL,
        etag TEXT NOT NULL,
        document TEXT NOT NULL,
        PRIMARY KEY (place, key)
    ) STRICT";

/// Documents in a SQLite file.
#[derive(Debug)]
pub struct SqliteStore(Mutex<Connection>);

impl SqliteStore {
    /// The store in the file at `path`, encrypted with `key`, 64 hexadecimal digits. It is made if
    /// it is not there, and encrypted if it is not yet, as no desk's was before E6. A file that is
    /// damaged or has another key is set aside, as `.damaged`. Without the key, or with a file that
    /// cannot be used, such as on a full disk, this leaves the file alone and gives a store that
    /// lasts as long as the desk runs, so its apps open all the same.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`] when SQLite does not even work in memory.
    pub fn open(
        path: &Path,
        key: Result<SecretString, qordia_auth::StoreError>,
    ) -> Result<Self, StoreError> {
        let opened = key.map_err(Box::from);
        match opened.and_then(|key| file::open(path, &key)) {
            Ok(connection) => Ok(Self(Mutex::new(connection))),
            Err(error) => {
                tracing::error!(%error, "the desk forgets its layouts and state when it quits");
                Self::in_memory()
            }
        }
    }

    /// A store that lasts as long as the desk runs, and writes nothing to disk, not even while it
    /// sorts.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unavailable`] when SQLite does not work in memory.
    pub fn in_memory() -> Result<Self, StoreError> {
        let opened = Connection::open_in_memory().and_then(|connection| {
            connection.pragma_update(None, "temp_store", "MEMORY")?;
            connect(connection)
        });
        let connection = opened.map_err(|error| StoreError::unavailable(&error))?;
        Ok(Self(Mutex::new(connection)))
    }
}

fn connect(connection: Connection) -> rusqlite::Result<Connection> {
    connection.busy_timeout(BUSY)?;
    // Readers and the writer do not wait for each other, and neither waits for the disk. A crash of
    // the desk loses nothing, and a power cut only the last changes.
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    connection.execute_batch(TABLE)?;
    Ok(connection)
}

fn etag(row: &Row<'_>) -> rusqlite::Result<Etag> {
    row.get(0).map(Etag)
}

impl StateStore for SqliteStore {
    fn read(&self, place: &Place, key: &Key) -> Result<Option<Stored>, StoreError> {
        const SQL: &str = "SELECT etag, document FROM documents WHERE place = ?1 AND key = ?2";
        let connection = lock(&self.0);
        let row = connection
            .prepare_cached(SQL)
            .and_then(|mut select| {
                let at = params![place.to_string(), key.as_str()];
                select.query_row(at, |row| Ok((etag(row)?, row.get::<_, String>(1)?)))
            })
            .optional()
            .map_err(|error| StoreError::unavailable(&error))?;
        drop(connection);
        let stored = row.map(|(etag, document)| Stored::read(etag, document.as_bytes()));
        stored.transpose()
    }

    fn write(
        &self,
        place: &Place,
        key: &Key,
        document: &StateDocument,
        expected: &Expected,
    ) -> Result<Etag, StoreError> {
        const CREATE: &str = "
            INSERT INTO documents (place, key, etag, document)
            VALUES (?1, ?2, lower(hex(randomblob(16))), ?3)
            ON CONFLICT DO NOTHING RETURNING etag";
        const REPLACE: &str = "
            UPDATE documents SET etag = lower(hex(randomblob(16))), document = ?3
            WHERE place = ?1 AND key = ?2 AND etag = ?4 RETURNING etag";
        let (place, document) = (place.to_string(), encode(document)?);
        let connection = lock(&self.0);
        let written = match expected {
            Expected::Absent => {
                let row = params![place, key.as_str(), document];
                connection.query_row(CREATE, row, etag)
            }
            Expected::Is(Etag(expected)) => {
                let row = params![place, key.as_str(), document, expected];
                connection.query_row(REPLACE, row, etag)
            }
        };
        let written = written
            .optional()
            .map_err(|error| StoreError::unavailable(&error))?;
        written.ok_or(StoreError::Stale)
    }

    fn remove(&self, place: &Place, key: &Key, expected: &Etag) -> Result<(), StoreError> {
        const SQL: &str = "DELETE FROM documents WHERE place = ?1 AND key = ?2 AND etag = ?3";
        let row = params![place.to_string(), key.as_str(), expected.0];
        let removed = lock(&self.0)
            .execute(SQL, row)
            .map_err(|error| StoreError::unavailable(&error))?;
        if removed == 0 {
            Err(StoreError::Stale)
        } else {
            Ok(())
        }
    }

    fn list(&self, place: &Place, after: Option<&Key>) -> Result<Page, StoreError> {
        const SQL: &str = "
            SELECT etag, key FROM documents WHERE place = ?1 AND key > ?2 ORDER BY key LIMIT ?3";
        let after = after.map_or("", Key::as_str);
        let connection = lock(&self.0);
        let mut select = connection
            .prepare_cached(SQL)
            .map_err(|error| StoreError::unavailable(&error))?;
        let rows = select
            .query_map(params![place.to_string(), after, Page::rows()], |row| {
                Ok((etag(row)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| StoreError::unavailable(&error))?;
        let entries = rows.map(|row| {
            let (etag, key) = row.map_err(|error| StoreError::unavailable(&error))?;
            Ok((Key::stored(&key)?, etag))
        });
        Ok(Page::cut(entries.collect::<Result<_, StoreError>>()?))
    }
}

#[cfg(test)]
mod tests {
    use qordia_workspace::{PlatformId, fakes::check_store};

    use super::*;

    #[test]
    fn memory_is_a_store_that_keeps_nothing_in_files() {
        let store = SqliteStore::in_memory().unwrap();
        check_store(&store, &PlatformId::parse("trading").unwrap()).unwrap();
        let connection = lock(&store.0);
        let temp_store: i64 = connection
            .pragma_query_value(None, "temp_store", |row| row.get(0))
            .unwrap();
        // 2 is MEMORY.
        assert_eq!(temp_store, 2);
    }
}
