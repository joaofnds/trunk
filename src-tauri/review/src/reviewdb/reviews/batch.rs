use super::super::ids::ReviewId;
use super::belongs_to;
use crate::reviewdb::statements::Statements;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::error::TrunkError;

/// Hand every held thread and reply in the review to the agent.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a write fails.
pub fn send_batch(
    conn: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    belongs_to(conn, repo_path, id)?;

    conn.run(
        "UPDATE replies SET pending = 0, updated_at = ?2
         WHERE pending = 1 AND thread_id IN (SELECT id FROM threads WHERE review_id = ?1)",
        rusqlite::params![id, now],
    )?;
    conn.run(
        "UPDATE threads SET pending = 0, updated_at = ?2 WHERE pending = 1 AND review_id = ?1",
        rusqlite::params![id, now],
    )?;
    conn.run(
        "UPDATE reviews SET updated_at = ?2 WHERE id = ?1",
        rusqlite::params![id, now],
    )?;

    Ok(())
}

/// Whether the review holds a batch, which a comment submitted to send joins
/// rather than overtaking.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub(crate) fn holds_batch(conn: &Connection, id: &ReviewId) -> Result<bool, TrunkError> {
    conn.one(
        "SELECT EXISTS (SELECT 1 FROM threads WHERE review_id = ?1 AND pending = 1)
             OR EXISTS (SELECT 1 FROM replies p JOIN threads t ON t.id = p.thread_id
                        WHERE t.review_id = ?1 AND p.pending = 1)",
        [id],
        |row| row.get(0),
    )
}
