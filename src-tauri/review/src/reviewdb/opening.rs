use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use trunk_git::error::{Code, TrunkError};

use super::statements::Statements;
use super::{DB_FILE, Store, revision, schema, sqlite_error};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// # Errors
///
/// Returns `store_newer` when the store's schema is newer than this build,
/// `io_error` when `data_dir` cannot be created, and the `SQLite` error when the
/// store will not open or migrate.
pub fn open(data_dir: &Path) -> Result<Store, TrunkError> {
    std::fs::create_dir_all(data_dir)?;

    // Only corruption is quarantined. Every other failure, such as a full disk or a
    // read-only volume, may pass, and moving aside the one database that holds every
    // repository's reviews looks to the user like losing them.
    match open_in(data_dir) {
        Ok(store) => Ok(store),
        Err(error) if error.code == Code::StoreCorrupt => {
            quarantine_db(&data_dir.join(DB_FILE))?;
            open_in(data_dir)
        }
        Err(error) => Err(error),
    }
}

/// # Errors
/// Returns `store_newer` for an unsupported schema, or the SQLite error when
/// the existing database or its revision record cannot be read.
pub fn verify_readable(data_dir: &Path) -> Result<(), TrunkError> {
    let mut connection = Connection::open_with_flags(
        data_dir.join(DB_FILE),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(sqlite_error)?;
    connection
        .busy_timeout(BUSY_TIMEOUT)
        .map_err(sqlite_error)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(sqlite_error)?;
    schema::version_guard(&transaction)?;
    if schema::user_version(&transaction)? == 0 {
        let empty: bool = transaction.one(
            "SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*')",
            [],
            |row| row.get(0),
        )?;
        if !empty {
            return Err(TrunkError::new(
                Code::StoreIncomplete,
                "Review store has an incomplete schema",
            ));
        }
    } else {
        revision(&transaction)?;
    }

    transaction.commit().map_err(sqlite_error)
}

fn open_in(data_dir: &Path) -> Result<Store, TrunkError> {
    let connection = Connection::open(data_dir.join(DB_FILE)).map_err(sqlite_error)?;
    connection
        .busy_timeout(BUSY_TIMEOUT)
        .map_err(sqlite_error)?;

    // Before any pragma that writes the file: `journal_mode = WAL` rewrites the
    // header, so a store this build must refuse would be modified on the way to
    // refusing it.
    schema::version_guard(&connection)?;

    connection
        .pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))
        .map_err(sqlite_error)?;
    connection
        .pragma_update(None, "synchronous", "NORMAL")
        .map_err(sqlite_error)?;
    // SQLite defaults foreign keys OFF, per connection. `active_review`'s cascade
    // is what makes review deletion leave no dangling pointer.
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(sqlite_error)?;

    schema::migrate(&connection)?;

    Ok(Store {
        connection: Mutex::new(connection),
        data_dir: data_dir.to_path_buf(),
    })
}

/// The three files move together, since a stale `-wal` beside a fresh empty database is a
/// corrupt store again.
fn quarantine_db(path: &Path) -> Result<(), TrunkError> {
    let mut suffix = String::from("corrupt");
    let mut attempt = 2;
    while path.with_extension(format!("db.{suffix}")).exists() {
        suffix = format!("corrupt-{attempt}");
        attempt += 1;
    }

    for sidecar in ["", "-wal", "-shm"] {
        let from = sidecar_path(path, sidecar);
        if !from.exists() {
            continue;
        }

        let to = sidecar_path(&path.with_extension(format!("db.{suffix}")), sidecar);
        std::fs::rename(&from, &to)?;
    }

    Ok(())
}

fn sidecar_path(path: &Path, sidecar: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(sidecar);

    PathBuf::from(name)
}

#[cfg(test)]
mod tests;
