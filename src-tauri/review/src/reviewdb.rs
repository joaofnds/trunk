//! The persistent review store: one SQLite database in the app data dir holding
//! every repo's reviews, threads, drafts, pointers and snapshot OIDs, keyed by
//! canonical repo path as data.

mod anchor;
pub mod commits;
mod data_dir;
pub mod drafts;
#[cfg(unix)]
pub mod events;
pub mod follows;
pub mod history;
pub mod ids;
pub mod minted;
mod opening;
pub mod pins;
pub mod poll;
pub mod replies;
pub mod reviews;
pub mod schema;
pub mod snapshots;
pub mod stale;
mod statements;
pub mod threads;
pub mod visible;
mod words;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use trunk_git::error::{Code, TrunkError};

pub use data_dir::data_dir_for;
pub use opening::{open, verify_readable};
use statements::Statements;

/// The database file name under the app data dir, where the CLI finds it too.
pub const DB_FILE: &str = "reviews.db";

#[derive(Debug)]
pub struct Store {
    conn: Mutex<Connection>,
    data_dir: PathBuf,
}

impl Store {
    /// Where this store lives, which a subscriber hands to `events::subscribe`.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Run `f` inside one `BEGIN IMMEDIATE` transaction.
    ///
    /// `Connection::transaction()` defaults to `Deferred`, which takes its write
    /// lock late, so a transaction that reads and then writes, as most here do,
    /// fails the upgrade with `SQLITE_BUSY_SNAPSHOT` under WAL, and the busy
    /// handler is not consulted for that error.
    ///
    /// `f` receives the transaction, never the `Store`, since calling `read` or
    /// `write` from inside deadlocks on the store's lock.
    ///
    /// # Errors
    ///
    /// Returns whatever `f` returns, `store_newer` when the store's schema is
    /// newer than this build, and the `SQLite` error when the transaction fails.
    pub fn write<T>(
        &self,
        f: impl FnOnce(&Transaction) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        self.write_if(f, |_| true)
    }

    /// A write the poll must not announce: draft autosave and refs-only
    /// staleness projections. Their owners refresh directly; a broad poll
    /// announcement would reread every thread and current-file pin.
    ///
    /// # Errors
    ///
    /// Returns whatever `f` returns, `store_newer` when the store's schema is
    /// newer than this build, and the `SQLite` error when the transaction fails.
    pub(crate) fn write_quiet<T>(
        &self,
        f: impl FnOnce(&Transaction) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        self.write_if(f, |_| false)
    }

    /// A write whose own result decides whether the poll hears about it.
    ///
    /// The staleness recompute runs on every filesystem event and usually
    /// changes nothing; announcing those passes would refetch every thread in
    /// the panel on any unrelated `.git` write. `announce` reads the value `f`
    /// produced, the count of rows it changed, inside the same transaction,
    /// so the decision can never disagree with what was written.
    ///
    /// # Errors
    ///
    /// Returns whatever `f` returns, `store_newer` when the store's schema is
    /// newer than this build, and the `SQLite` error when the transaction fails.
    ///
    /// # Panics
    ///
    /// Panics when the store's connection lock is poisoned.
    pub fn write_if<T>(
        &self,
        f: impl FnOnce(&Transaction) -> Result<T, TrunkError>,
        announce: impl FnOnce(&T) -> bool,
    ) -> Result<T, TrunkError> {
        let mut conn = self.conn.lock().unwrap();

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sqlite_error)?;
        // Inside the lock the guard cannot be overtaken: a newer build committing
        // its migration between the check and the write is the integrity failure
        // the guard exists to prevent.
        schema::version_guard(&tx)?;
        let value = f(&tx)?;
        let bump = announce(&value);
        if bump {
            tx.run("UPDATE store_meta SET revision = revision + 1", [])?;
        }
        tx.commit().map_err(sqlite_error)?;
        // The ring needs no connection, and holding the lock through it would
        // block the next writer on a syscall that is not its business.
        drop(conn);

        // Ring only after the commit is durable: a subscriber woken early
        // would read the pre-commit revision and swallow the ring.
        #[cfg(unix)]
        if bump {
            events::ring(&self.data_dir);
        }

        Ok(value)
    }

    /// Run `f` inside one read transaction, so every query it makes sees the
    /// same snapshot even while another process commits between them. The
    /// version guard runs in that snapshot too: a process must never read a
    /// store whose schema it does not know.
    ///
    /// # Errors
    ///
    /// Returns whatever `f` returns, `store_newer` when the store's schema is
    /// newer than this build, and the `SQLite` error when the transaction fails.
    ///
    /// # Panics
    ///
    /// Panics when the store's connection lock is poisoned.
    pub fn read<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        let mut conn = self.conn.lock().unwrap();

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(sqlite_error)?;
        schema::version_guard(&tx)?;
        let value = f(&tx)?;
        tx.commit().map_err(sqlite_error)?;
        drop(conn);

        Ok(value)
    }
}

/// The store's mutation counter, which the poll compares to decide whether a
/// `data_version` movement deserves an emit.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn revision(conn: &Connection) -> Result<i64, TrunkError> {
    conn.one("SELECT revision FROM store_meta", [], |row| row.get(0))
}

/// Translate a driver failure into a stable error, telling corruption apart because
/// only a corrupt store is quarantined.
#[must_use]
pub fn sqlite_error(e: rusqlite::Error) -> TrunkError {
    use rusqlite::ErrorCode;

    let corrupt = matches!(
        &e,
        rusqlite::Error::SqliteFailure(f, _)
            if matches!(f.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    );

    TrunkError::new(
        if corrupt {
            Code::StoreCorrupt
        } else {
            Code::Store
        },
        e.to_string(),
    )
}

/// The primary-key form of a canonical repo path. Every table keyed by repo path
/// goes through this, so no two tables can disagree on the key.
#[must_use]
pub(crate) fn repo_key(repo_path: &Path) -> String {
    repo_path.to_string_lossy().into_owned()
}

/// Wall-clock seconds, for `created_at` / `updated_at`. Every store function
/// takes the timestamp as an argument instead of reading the clock itself, so a
/// test can pin it.
#[must_use]
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod test_store;
#[cfg(test)]
mod tests;
