use std::path::Path;

use rusqlite::Connection;
use trunk_git::error::TrunkError;

use super::super::ids::ReviewId;
use super::belongs_to;
use crate::reviewdb::repo_key;
use crate::reviewdb::statements::Statements;

/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a query or the write fails.
pub fn archive(
    connection: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    belongs_to(connection, repo_path, id)?;

    connection.run(
        "UPDATE reviews SET archived = 1, updated_at = ?2 WHERE id = ?1",
        rusqlite::params![id, now],
    )?;
    connection.run(
        "DELETE FROM active_review WHERE repo_path = ?1 AND review_id = ?2",
        rusqlite::params![repo_key(repo_path), id],
    )?;

    Ok(())
}

/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a query or the write fails.
pub fn unarchive(
    connection: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    belongs_to(connection, repo_path, id)?;

    connection.run(
        "UPDATE reviews SET archived = 0, updated_at = ?2 WHERE id = ?1",
        rusqlite::params![id, now],
    )?;

    Ok(())
}
