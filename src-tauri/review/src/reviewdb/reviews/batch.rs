use std::path::Path;

use rusqlite::Connection;
use trunk_git::error::TrunkError;

use super::super::ids::ReviewId;
use super::belongs_to;
use crate::reviewdb::statements::Statements;

/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a write fails.
pub fn send_batch(
    connection: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    belongs_to(connection, repo_path, id)?;

    connection.run(
        "UPDATE replies SET pending = 0, updated_at = ?2
         WHERE pending = 1 AND thread_id IN (SELECT id FROM threads WHERE review_id = ?1)",
        rusqlite::params![id, now],
    )?;
    connection.run(
        "UPDATE threads SET pending = 0, updated_at = ?2 WHERE pending = 1 AND review_id = ?1",
        rusqlite::params![id, now],
    )?;
    connection.run(
        "UPDATE reviews SET updated_at = ?2 WHERE id = ?1",
        rusqlite::params![id, now],
    )?;

    Ok(())
}

pub(crate) fn holds_batch(connection: &Connection, id: &ReviewId) -> Result<bool, TrunkError> {
    connection.one(
        "SELECT EXISTS (SELECT 1 FROM threads WHERE review_id = ?1 AND pending = 1)
             OR EXISTS (SELECT 1 FROM replies p JOIN threads t ON t.id = p.thread_id
                        WHERE t.review_id = ?1 AND p.pending = 1)",
        [id],
        |row| row.get(0),
    )
}
