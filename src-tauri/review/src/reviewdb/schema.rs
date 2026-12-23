//! Schema DDL and the `user_version` migration ladder.
//!
//! The version guard runs on every store access path — open, read and write —
//! never open-time only: a still-running old process whose poll fires after a
//! newer build migrated the store must refuse that operation too (D4).

use super::sqlite_error;
use super::statements::Statements;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use trunk_git::error::{Code, TrunkError};

/// The schema this build writes: the version of the last step.
pub const CURRENT_VERSION: i64 = STEPS[STEPS.len() - 1].0;

/// Each version and what brings a store of the version before it there, oldest first.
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

/// A dev store may carry `user_version = 8` from an unreleased commit that numbered
/// an earlier cleanup 8, before this build's own v8 existed.
///
/// Its schema is what v7 produces, so the version is the only thing wrong: renumber it
/// to 7 so the ladder brings it up to a real 8. Refusing it would tell the user to
/// restart, which never helps, and leave the app unusable against that store forever.
///
/// The version is no longer enough to tell that store from a properly migrated
/// one, so this asks the schema: a store stamped 8 that lacks v8's own columns
/// did not run v8, whatever stamped it. Probing `pin_seq` instead would miss the
/// store that unreleased build produced and then dropped its own `pin_seq` from,
/// and would accept a stamped-8 store carrying neither.
///
/// # Errors
///
/// Returns the `SQLite` error when reading the version, probing for the
/// column, or restamping the version fails.
pub fn accept_unreleased_v8(conn: &Connection) -> Result<(), TrunkError> {
    if user_version(conn)? != 8 {
        return Ok(());
    }

    if has_column(conn, "threads", "pin_block")? {
        return Ok(());
    }

    conn.execute_batch("PRAGMA user_version = 7;")
        .map_err(sqlite_error)?;

    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, TrunkError> {
    conn.one(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)",
        rusqlite::params![table, column],
        |row| row.get(0),
    )
}

/// The schema version stamped on the store.
///
/// # Errors
///
/// Returns the `SQLite` error when the pragma will not read.
pub fn user_version(conn: &Connection) -> Result<i64, TrunkError> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(sqlite_error)
}

/// Refuse a store whose schema this build does not know. Explicit, never silent,
/// never destructive — the caller surfaces a restart prompt.
///
/// # Errors
///
/// Returns `store_newer` when the store's schema is newer than this build
/// knows, and the `SQLite` error when the version will not read.
pub fn version_guard(conn: &Connection) -> Result<(), TrunkError> {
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
/// version 0, the loser's `CREATE TABLE` fails "already exists", and — before
/// `sqlite_error` learned to classify corruption — that error quarantined a
/// perfectly healthy database.
///
/// # Errors
///
/// Returns `store_newer` when the store is newer than this build, and the
/// `SQLite` error when a migration step or the transaction fails.
pub fn migrate(conn: &Connection) -> Result<(), TrunkError> {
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
