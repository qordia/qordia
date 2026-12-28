//! The desk's file: opening it with its key, encrypting one from before there were keys, and setting
//! aside one that is damaged.

use std::error::Error;
use std::fs::{self, File};
use std::io::{ErrorKind, Read as _};
use std::path::Path;

use qordia_auth::{ExposeSecret, SecretString};
use rusqlite::{Connection, ErrorCode, OptionalExtension, ffi, params};

use crate::connect;

/// What a SQLite file that is not encrypted starts with.
const SQLITE: &[u8; 16] = b"SQLite format 3\0";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The database in the file at `path`, as [`crate::SqliteStore::open`] says.
pub(crate) fn open(path: &Path, key: &SecretString) -> Result<Connection> {
    // What goes wrong with the folder shows when the file is opened.
    let _made = path.parent().map(fs::create_dir_all);
    match encrypt(path, key).and_then(|()| open_encrypted(path, key)) {
        Err(error) if is_damaged(&*error) => {
            let aside = path.with_extension("damaged");
            tracing::warn!(%error, ?aside, "the saved state is damaged, and is set aside");
            let _moved = fs::rename(path, aside);
            open_encrypted(path, key)
        }
        opened => opened,
    }
}

fn open_encrypted(path: &Path, key: &SecretString) -> Result<Connection> {
    let connection = Connection::open(path)?;
    // Before anything that reads the file.
    connection.pragma_update(None, "key", raw(key))?;
    let connection = connect(connection)?;
    check_pages(&connection)?;
    Ok(connection)
}

/// `key` as SQLCipher takes the bytes of a key, and not a password to make one from.
fn raw(key: &SecretString) -> String {
    format!("x'{}'", key.expose_secret())
}

/// Finds a page that does not decrypt, as SQLCipher reads and writes nothing more once it meets one.
fn check_pages(connection: &Connection) -> Result<()> {
    // First, as the log may still hold a page that a power cut left half written in the file.
    connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    let bad = connection
        .query_row("PRAGMA cipher_integrity_check", [], |row| row.get(0))
        .optional()?;
    match bad {
        None => Ok(()),
        bad => {
            let code = ffi::Error::new(ffi::SQLITE_CORRUPT);
            Err(rusqlite::Error::SqliteFailure(code, bad).into())
        }
    }
}

/// Whether the file at `path` is a SQLite file that is not encrypted.
fn is_plain(path: &Path) -> Result<bool> {
    let mut start = [0; SQLITE.len()];
    match File::open(path).and_then(|mut file| file.read_exact(&mut start)) {
        Ok(()) => Ok(start == *SQLITE),
        // Not there, or too short to be one.
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::UnexpectedEof) => {
            Ok(false)
        }
        Err(error) => Err(error.into()),
    }
}

/// If the file at `path` is plain, puts in its place one with the same documents, encrypted with
/// `key`. If that fails part way, it leaves the plain file as it was.
fn encrypt(path: &Path, key: &SecretString) -> Result<()> {
    if !is_plain(path)? {
        return Ok(());
    }
    let encrypted = path.with_extension("encrypted");
    // Over what a run that ended part way left.
    fs::write(&encrypted, "")?;
    let plain = Connection::open(path)?;
    // Moves what the log holds into the file, and deletes the log, which must not stay beside the
    // encrypted one.
    plain.pragma_update(None, "journal_mode", "DELETE")?;
    let attach = params![encrypted.to_string_lossy(), raw(key)];
    plain.execute("ATTACH DATABASE ?1 AS encrypted KEY ?2", attach)?;
    plain.query_row("SELECT sqlcipher_export('encrypted')", [], |_| Ok(()))?;
    plain.close().map_err(|(_, error)| error)?;
    Ok(fs::rename(&encrypted, path)?)
}

fn is_damaged(error: &(dyn Error + 'static)) -> bool {
    let error = error.downcast_ref::<rusqlite::Error>();
    matches!(
        error.and_then(rusqlite::Error::sqlite_error_code),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use qordia_core::lock;
    use qordia_workspace::fakes::{check_store, document, place};
    use qordia_workspace::{
        Etag, Expected, Key, Place, PlatformId, StateStore, Stored, SyncedKind,
    };

    use super::*;
    use crate::SqliteStore;

    fn key() -> SecretString {
        "2dd29ca851e7b56e4697b0e1f08507293d761a05ce4d1b628663f411a8086d99"
            .to_owned()
            .into()
    }

    /// Whether a file in `folder` holds what `document(1)` says, or the name of its table.
    fn is_readable(folder: &Path) -> bool {
        let files = fs::read_dir(folder).unwrap();
        files.into_iter().any(|file| {
            let bytes = fs::read(file.unwrap().path()).unwrap();
            let holds = |text: &str| bytes.windows(text.len()).any(|at| at == text.as_bytes());
            holds("Morning") || holds("documents")
        })
    }

    fn layout() -> (Place, Key) {
        let desk = PlatformId::parse("trading").unwrap();
        (
            place(&desk, SyncedKind::Workspace),
            Key::parse("Morning").unwrap(),
        )
    }

    /// A store at `path` that holds `document(1)`, and its etag.
    fn with_layout(path: &Path) -> (SqliteStore, Etag) {
        let store = SqliteStore::open(path, Ok(key())).unwrap();
        let (place, name) = layout();
        let written = store.write(&place, &name, &document(1), &Expected::Absent);
        (store, written.unwrap())
    }

    #[test]
    fn a_file_is_a_store() {
        let folder = tempfile::tempdir().unwrap();
        let store = SqliteStore::open(&folder.path().join("new/state.db"), Ok(key())).unwrap();
        check_store(&store, &PlatformId::parse("trading").unwrap()).unwrap();
    }

    #[test]
    fn documents_outlast_the_desk() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let (place, name) = layout();
        let (store, etag) = with_layout(&path);
        assert!(path.with_extension("db-wal").exists());
        assert!(!is_readable(folder.path()), "with its log");
        drop(store);
        assert!(!is_readable(folder.path()));
        let read = SqliteStore::open(&path, Ok(key()))
            .unwrap()
            .read(&place, &name)
            .unwrap();
        assert_eq!(
            read,
            Some(Stored {
                document: document(1),
                etag
            })
        );
    }

    /// The file is what `with_layout` wrote with SQLCipher 4.20, which 0.1.0-rc.3 has.
    #[test]
    fn the_file_of_an_older_runtime_opens() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let older = include_bytes!("../tests/fixtures/sqlcipher-4.20.db");
        fs::write(&path, older).unwrap();
        let (place, name) = layout();
        let store = SqliteStore::open(&path, Ok(key())).unwrap();
        let read = store.read(&place, &name).unwrap().unwrap();
        assert_eq!(read.document, document(1));
    }

    #[test]
    fn a_desk_without_a_usable_file_still_has_a_store() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        fs::write(&file, "").unwrap();
        for path in [folder.path(), &file.join("state.db")] {
            let store = SqliteStore::open(path, Ok(key())).unwrap();
            check_store(&store, &PlatformId::parse("trading").unwrap()).unwrap();
        }
    }

    #[test]
    fn only_the_key_opens_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let (place, name) = layout();
        drop(with_layout(&path));
        let keyless = Connection::open(&path).unwrap();
        let read = keyless.execute_batch("SELECT * FROM documents");
        assert!(is_damaged(&read.unwrap_err()));
        drop(keyless);
        let other = "0".repeat(64).into();
        let store = SqliteStore::open(&path, Ok(other)).unwrap();
        assert_eq!(store.read(&place, &name).unwrap(), None);
        assert!(path.with_extension("damaged").exists(), "its key was lost");
    }

    #[test]
    fn a_plain_file_is_encrypted_with_what_its_log_holds() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let (place, name) = layout();
        let plain = SqliteStore(Mutex::new(
            connect(Connection::open(&path).unwrap()).unwrap(),
        ));
        let etag = plain
            .write(&place, &name, &document(1), &Expected::Absent)
            .unwrap();
        // As a power cut leaves them: the document is only in the log.
        let [file, log] = ["db", "db-wal"].map(|it| fs::read(path.with_extension(it)).unwrap());
        drop(plain);
        fs::write(&path, file).unwrap();
        fs::write(path.with_extension("db-wal"), log).unwrap();
        fs::write(path.with_extension("encrypted"), "half done").unwrap();
        assert!(is_readable(folder.path()));

        let store = SqliteStore::open(&path, Ok(key())).unwrap();
        let document = document(1);
        assert_eq!(
            store.read(&place, &name).unwrap(),
            Some(Stored { document, etag })
        );
        assert!(!is_readable(folder.path()));
        assert!(!path.with_extension("encrypted").exists());
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let (place, name) = layout();
        let (store, first) = with_layout(&path);
        // From here on the log has only the pages that change, so it cannot make up for the file.
        lock(&store.0)
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
            .unwrap();
        store
            .write(&place, &name, &document(2), &Expected::Is(first))
            .unwrap();
        let log = fs::read(path.with_extension("db-wal")).unwrap();
        drop(store);
        // Damaged beyond any key, and as a plain file.
        for start in [&b"x"[..], SQLITE] {
            let mut file = b"x".repeat(8192);
            file[..start.len()].copy_from_slice(start);
            fs::write(&path, file).unwrap();
            fs::write(path.with_extension("db-wal"), &log).unwrap();
            let store = SqliteStore::open(&path, Ok(key())).unwrap();
            assert_eq!(store.read(&place, &name).unwrap(), None);
            store
                .write(&place, &name, &document(3), &Expected::Absent)
                .unwrap();
            fs::remove_file(path.with_extension("damaged")).unwrap();
        }
    }

    #[test]
    fn a_file_with_one_spoilt_page_is_set_aside() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        drop(SqliteStore::open(&path, Ok(key())).unwrap());
        let mut file = fs::read(&path).unwrap();
        *file.last_mut().unwrap() ^= 1;
        fs::write(&path, &file).unwrap();
        let store = SqliteStore::open(&path, Ok(key())).unwrap();
        check_store(&store, &PlatformId::parse("trading").unwrap()).unwrap();
        assert!(path.with_extension("damaged").exists());
    }

    #[test]
    fn without_the_key_the_file_is_left_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        drop(SqliteStore::open(&path, Ok(key())).unwrap());
        let file = fs::read(&path).unwrap();
        let locked = qordia_auth::StoreError("locked".to_owned());
        let store = SqliteStore::open(&path, Err(locked)).unwrap();
        check_store(&store, &PlatformId::parse("trading").unwrap()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), file);
    }

    #[cfg(windows)]
    #[test]
    fn a_plain_file_that_another_program_holds_is_left_as_it_is() {
        use std::os::windows::fs::OpenOptionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        drop(connect(Connection::open(&path).unwrap()).unwrap());
        let held = File::options().read(true).share_mode(0).open(&path);
        drop(SqliteStore::open(&path, Ok(key())).unwrap());
        drop(held.unwrap());
        assert!(is_plain(&path).unwrap());
        assert!(!path.with_extension("damaged").exists());
    }
}
