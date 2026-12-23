//! Which review a repository's next comment lands in.

use super::super::ids::ReviewId;
use super::{belongs_to, create, get};
use crate::reviewdb::repo_key;
use crate::reviewdb::statements::Statements;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};

/// The id of the review the repo points at, or `None` when it points at nothing.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn active(conn: &Connection, repo_path: &Path) -> Result<Option<ReviewId>, TrunkError> {
    conn.first(
        "SELECT review_id FROM active_review WHERE repo_path = ?1",
        [repo_key(repo_path)],
        |row| row.get(0),
    )
}

/// The review a read asked for by id, or the active one when it named none.
///
/// # Errors
///
/// Returns `not_found` when `requested` names a review outside `repo_path`, and
/// the `SQLite` error when a query fails.
pub fn requested_or_active(
    conn: &Connection,
    repo_path: &Path,
    requested: Option<&ReviewId>,
) -> Result<Option<ReviewId>, TrunkError> {
    let Some(id) = requested else {
        return active(conn, repo_path);
    };

    belongs_to(conn, repo_path, id)?;

    Ok(Some(id.clone()))
}

/// Point the repo at `review_id` without checking that it belongs there.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn set_active(
    conn: &Connection,
    repo_path: &Path,
    review_id: &ReviewId,
) -> Result<(), TrunkError> {
    conn.run(
        "INSERT INTO active_review (repo_path, review_id) VALUES (?1, ?2)
         ON CONFLICT(repo_path) DO UPDATE SET review_id = excluded.review_id",
        rusqlite::params![repo_key(repo_path), review_id],
    )?;

    Ok(())
}

/// The active review, creating a fresh one when the repo has none.
///
/// A review opens when its first comment is submitted, inside that transaction,
/// never when the composer opens.
///
/// # Errors
///
/// Returns the `SQLite` error when reading the pointer, creating the review, or
/// writing the pointer back fails.
pub fn ensure_active(
    conn: &Connection,
    repo_path: &Path,
    now: i64,
) -> Result<ReviewId, TrunkError> {
    if let Some(id) = active(conn, repo_path)? {
        return Ok(id);
    }

    let id = create(conn, repo_path, None, now)?;
    set_active(conn, repo_path, &id)?;

    Ok(id)
}

/// Point the repo at `review_id`, refusing an id that belongs to another repo
/// and a review the user archived, since new comments land in the active one.
///
/// # Errors
///
/// Returns `not_found` when `review_id` belongs to another repo or to none,
/// `archived` when the review is archived, and the `SQLite` error when a query
/// or the write fails.
pub fn set_active_checked(
    conn: &Connection,
    repo_path: &Path,
    review_id: &ReviewId,
) -> Result<(), TrunkError> {
    belongs_to(conn, repo_path, review_id)?;
    if get(conn, review_id)?.is_some_and(|review| review.archived) {
        return Err(TrunkError::new(
            Code::Archived,
            "Unarchive this review before making it active",
        ));
    }

    set_active(conn, repo_path, review_id)
}
