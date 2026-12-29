mod anchor;
pub mod commits;
pub mod drafts;
#[cfg(unix)]
pub mod events;
pub mod follows;
pub mod history;
pub mod ids;
pub mod minted;
mod opening;
pub(crate) mod pins;
pub mod poll;
pub mod replies;
pub mod reviews;
mod schema;
pub mod snapshots;
pub mod stale;
mod statements;
mod stored_commit;
pub mod threads;
pub mod visible;
mod words;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use trunk_git::error::{Code, TrunkError};

use statements::Statements;

pub use opening::{open, verify_readable};

pub const DB_FILE: &str = "reviews.db";

#[derive(Debug)]
pub struct Store {
    connection: Mutex<Connection>,
    data_dir: PathBuf,
}

impl Store {
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// `Connection::transaction()` defaults to `Deferred`, which fails a read that then
    /// writes with `SQLITE_BUSY_SNAPSHOT` under WAL, an error the busy handler is not
    /// consulted for.
    ///
    /// `f` receives the transaction, never the `Store`, since calling `read` or `write`
    /// from inside deadlocks on the store's lock.
    ///
    /// # Errors
    ///
    /// Returns whatever `f` returns, `store_newer` when the store's schema is
    /// newer than this build, and the `SQLite` error when the transaction fails.
    pub fn write<T>(
        &self,
        work: impl FnOnce(&Transaction) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        self.write_if(work, |_| true)
    }

    /// The poll must not announce a draft's save or discard, or a refs-only staleness
    /// projection. Their owners refresh directly, and an announcement would reread every
    /// thread and current-file pin.
    pub(crate) fn write_quiet<T>(
        &self,
        work: impl FnOnce(&Transaction) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        self.write_if(work, |_| false)
    }

    /// A staleness pass runs on every filesystem event and usually changes nothing, and
    /// announcing it would reread every thread in the panel.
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
        work: impl FnOnce(&Transaction) -> Result<T, TrunkError>,
        announce: impl FnOnce(&T) -> bool,
    ) -> Result<T, TrunkError> {
        let mut connection = self.connection.lock().unwrap();

        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sqlite_error)?;
        // Inside the lock the guard cannot be overtaken: a newer build committing
        // its migration between the check and the write is the integrity failure
        // the guard exists to prevent.
        schema::version_guard(&transaction)?;
        let value = work(&transaction)?;
        let bump = announce(&value);
        if bump {
            transaction.run("UPDATE store_meta SET revision = revision + 1", [])?;
        }
        transaction.commit().map_err(sqlite_error)?;
        // The ring needs no connection, and holding the lock through it would
        // block the next writer on a syscall that is not its business.
        drop(connection);

        // Ring only after the commit is durable: a subscriber woken early
        // would read the pre-commit revision and swallow the ring.
        #[cfg(unix)]
        if bump {
            events::ring(&self.data_dir);
        }

        Ok(value)
    }

    /// One transaction, so every query `f` makes sees the same snapshot even while
    /// another process commits between them. The version guard runs in that snapshot too:
    /// a process must never read a store whose schema it does not know.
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
        work: impl FnOnce(&Connection) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        let mut connection = self.connection.lock().unwrap();

        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(sqlite_error)?;
        schema::version_guard(&transaction)?;
        let value = work(&transaction)?;
        transaction.commit().map_err(sqlite_error)?;
        drop(connection);

        Ok(value)
    }
}

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn revision(connection: &Connection) -> Result<i64, TrunkError> {
    connection.one("SELECT revision FROM store_meta", [], |row| row.get(0))
}

/// Corruption is told apart because only a corrupt store is quarantined.
#[must_use]
pub(crate) fn sqlite_error(error: rusqlite::Error) -> TrunkError {
    use rusqlite::ErrorCode;

    let corrupt = matches!(
        &error,
        rusqlite::Error::SqliteFailure(f, _)
            if matches!(f.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    );

    TrunkError::new(
        if corrupt {
            Code::StoreCorrupt
        } else {
            Code::Store
        },
        error.to_string(),
    )
}

/// Every table keyed by repo path goes through this, so no two tables can disagree on the
/// key.
#[must_use]
pub(crate) fn repo_key(repo_path: &Path) -> String {
    repo_path.to_string_lossy().into_owned()
}

#[must_use]
#[expect(clippy::disallowed_methods, reason = "this is the real wall clock")]
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod test_store;
#[cfg(test)]
mod tests;
