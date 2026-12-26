//! Schema DDL and the `user_version` migration ladder.
//!
//! The version guard runs on every open, read and write, never at open alone, since an
//! old process still running after a newer build migrated the store has to refuse too.

use super::sqlite_error;
use super::statements::Statements;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use trunk_git::error::{Code, TrunkError};

pub(crate) const CURRENT_VERSION: i64 = STEPS[STEPS.len() - 1].0;

const STEPS: &[(i64, &str)] = &[
    (1, include_str!("schema/01_reviews_threads_and_drafts.sql")),
    (2, include_str!("schema/02_replies.sql")),
    (3, include_str!("schema/03_commit_subject.sql")),
    (4, include_str!("schema/04_store_revision.sql")),
    (5, include_str!("schema/05_snapshot_pins.sql")),
    (6, include_str!("schema/06_one_shape_of_snapshot_pins.sql")),
    (7, include_str!("schema/07_drop_pin_guards.sql")),
    (8, include_str!("schema/08_content_pin.sql")),
    (9, include_str!("schema/09_minted_snapshots.sql")),
    (10, include_str!("schema/10_thread_history.sql")),
    (11, include_str!("schema/11_archived_reviews.sql")),
    (12, include_str!("schema/12_held_comments.sql")),
    (13, include_str!("schema/13_whole_file_threads.sql")),
    (14, include_str!("schema/14_whole_file_drafts.sql")),
    (15, include_str!("schema/15_seen_replies.sql")),
    (16, include_str!("schema/16_followed_threads.sql")),
];

/// # Errors
///
/// Returns the `SQLite` error when the pragma will not read.
pub(crate) fn user_version(conn: &Connection) -> Result<i64, TrunkError> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(sqlite_error)
}

pub(crate) fn version_guard(conn: &Connection) -> Result<(), TrunkError> {
    if user_version(conn)? > CURRENT_VERSION {
        return Err(TrunkError::new(
            Code::StoreNewer,
            "This review store was written by a newer version of Trunk. Restart Trunk to pick it up",
        ));
    }

    Ok(())
}

/// Bring the store up to `CURRENT_VERSION`.
///
/// The version is re-read INSIDE the immediate transaction. Reading it outside
/// makes the ladder non-atomic: two processes opening a fresh store both see
/// version 0, and the loser's `CREATE TABLE` fails "already exists" on a perfectly
/// healthy database.
pub(crate) fn migrate(conn: &Connection) -> Result<(), TrunkError> {
    version_guard(conn)?;

    // v8 rebuilds `threads`, and `replies` cascades from it. With foreign keys
    // left on, dropping the old table deletes every reply in the store on the
    // way to a migration that only meant to add columns. SQLite ignores this
    // pragma inside a transaction, so it goes before BEGIN and is restored
    // after COMMIT, which is the rebuild procedure SQLite documents.
    let foreign_keys: bool = conn.one("PRAGMA foreign_keys", [], |row| row.get(0))?;
    conn.pragma_update(None, "foreign_keys", "OFF")
        .map_err(sqlite_error)?;

    let result = apply_pending(conn);

    conn.pragma_update(None, "foreign_keys", foreign_keys)
        .map_err(sqlite_error)?;

    result
}

fn apply_pending(conn: &Connection) -> Result<(), TrunkError> {
    let transaction =
        Transaction::new_unchecked(conn, TransactionBehavior::Immediate).map_err(sqlite_error)?;
    version_guard(&transaction)?;

    let stored = user_version(&transaction)?;
    for (version, step) in STEPS.iter().filter(|(version, _)| *version > stored) {
        transaction
            .execute_batch(&format!("{step} PRAGMA user_version = {version};"))
            .map_err(sqlite_error)?;
    }

    transaction.commit().map_err(sqlite_error)
}
