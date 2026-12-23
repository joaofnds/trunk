use super::super::ids::ReviewId;
use super::belongs_to;
use crate::reviewdb::repo_key;
use crate::reviewdb::statements::Statements;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::error::TrunkError;

/// Put a review away. Archiving the active review clears the repo's pointer,
/// so the next comment opens a fresh review rather than landing in one the
/// user put away.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a query or the write fails.
pub fn archive(
    conn: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    set_archived(conn, repo_path, id, true, now)?;

    conn.run(
        "DELETE FROM active_review WHERE repo_path = ?1 AND review_id = ?2",
        rusqlite::params![repo_key(repo_path), id],
    )?;

    Ok(())
}

/// Bring an archived review back as it was.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a query or the write fails.
pub fn unarchive(
    conn: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    now: i64,
) -> Result<(), TrunkError> {
    set_archived(conn, repo_path, id, false, now)
}

fn set_archived(
    conn: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    archived: bool,
    now: i64,
) -> Result<(), TrunkError> {
    belongs_to(conn, repo_path, id)?;

    conn.run(
        "UPDATE reviews SET archived = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, archived, now],
    )?;

    Ok(())
}
