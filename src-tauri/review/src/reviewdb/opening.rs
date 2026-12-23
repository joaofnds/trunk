use super::statements::Statements;
use super::{DB_FILE, Store, revision, schema, sqlite_error};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use trunk_git::error::{Code, TrunkError};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Open (creating if absent) the review store under `data_dir`, applying migrations
/// under the write lock.
///
/// A store whose `user_version` exceeds this build is refused with `store_newer` and
/// left untouched; an unreadable one is quarantined together with its `-wal` and `-shm`
/// sidecars and started empty.
///
/// # Errors
///
/// Returns `store_newer` when the store's schema is newer than this build,
/// `io` when `data_dir` cannot be created, and the `SQLite` error when the
/// store will not open or migrate.
pub fn open(data_dir: &Path) -> Result<Store, TrunkError> {
    std::fs::create_dir_all(data_dir).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
    let path = data_dir.join(DB_FILE);

    // Only corruption is quarantined. Every other failure, such as a full disk or a
    // read-only volume, may pass, and moving aside the one database that holds every
    // repository's reviews looks to the user like losing them.
    match open_at(&path, data_dir) {
        Ok(store) => Ok(store),
        Err(e) if e.code == Code::StoreCorrupt => {
            quarantine_db(&path)?;
            open_at(&path, data_dir)
        }
        Err(e) => Err(e),
    }
}

/// Verify an existing store in one read-only snapshot without migrating or quarantining it.
///
/// # Errors
/// Returns `store_newer` for an unsupported schema, or the SQLite error when
/// the existing database or its revision record cannot be read.
pub fn verify_readable(data_dir: &Path) -> Result<(), TrunkError> {
    let mut conn = Connection::open_with_flags(
        data_dir.join(DB_FILE),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(sqlite_error)?;
    conn.busy_timeout(BUSY_TIMEOUT).map_err(sqlite_error)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(sqlite_error)?;
    schema::version_guard(&tx)?;
    if schema::user_version(&tx)? == 0 {
        let empty: bool = tx.one(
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
        revision(&tx)?;
    }
    tx.commit().map_err(sqlite_error)
}

fn open_at(path: &Path, data_dir: &Path) -> Result<Store, TrunkError> {
    let conn = Connection::open(path).map_err(sqlite_error)?;
    conn.busy_timeout(BUSY_TIMEOUT).map_err(sqlite_error)?;

    // Before any pragma that writes the file: `journal_mode = WAL` rewrites the
    // header, so a store this build must refuse would be modified on the way to
    // refusing it.
    schema::accept_unreleased_v8(&conn)?;
    schema::version_guard(&conn)?;

    conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))
        .map_err(sqlite_error)?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(sqlite_error)?;
    // SQLite defaults foreign keys OFF, per connection. `active_review`'s cascade
    // is what makes review deletion leave no dangling pointer.
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(sqlite_error)?;

    schema::migrate(&conn)?;

    Ok(Store {
        conn: Mutex::new(conn),
        data_dir: data_dir.to_path_buf(),
    })
}

/// Rename an unreadable database and both WAL sidecars out of the way. The three
/// files move together, since a stale `-wal` beside a fresh empty database is a
/// corrupt store again.
fn quarantine_db(path: &Path) -> Result<(), TrunkError> {
    let mut suffix = String::from("corrupt");
    let mut n = 2;
    while path.with_extension(format!("db.{suffix}")).exists() {
        suffix = format!("corrupt-{n}");
        n += 1;
    }

    for sidecar in ["", "-wal", "-shm"] {
        let from = sidecar_path(path, sidecar);
        if !from.exists() {
            continue;
        }
        let to = sidecar_path(&path.with_extension(format!("db.{suffix}")), sidecar);
        std::fs::rename(&from, &to).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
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
