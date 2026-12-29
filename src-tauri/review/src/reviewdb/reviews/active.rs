use std::path::Path;

use rusqlite::Connection;
use trunk_git::error::{Code, TrunkError};

use super::super::ids::ReviewId;
use super::{belongs_to, create, get};
use crate::reviewdb::repo_key;
use crate::reviewdb::statements::Statements;

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn active(connection: &Connection, repo_path: &Path) -> Result<Option<ReviewId>, TrunkError> {
    connection.first(
        "SELECT review_id FROM active_review WHERE repo_path = ?1",
        [repo_key(repo_path)],
        |row| row.get(0),
    )
}

/// # Errors
///
/// Returns `not_found` when `requested` names a review outside `repo_path`, and
/// the `SQLite` error when a query fails.
pub(crate) fn requested_or_active(
    connection: &Connection,
    repo_path: &Path,
    requested: Option<&ReviewId>,
) -> Result<Option<ReviewId>, TrunkError> {
    let Some(id) = requested else {
        return active(connection, repo_path);
    };

    belongs_to(connection, repo_path, id)?;

    Ok(Some(id.clone()))
}

/// Does not check that the review belongs to the repo.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn set_active(
    connection: &Connection,
    repo_path: &Path,
    review_id: &ReviewId,
) -> Result<(), TrunkError> {
    connection.run(
        "INSERT INTO active_review (repo_path, review_id) VALUES (?1, ?2)
         ON CONFLICT(repo_path) DO UPDATE SET review_id = excluded.review_id",
        rusqlite::params![repo_key(repo_path), review_id],
    )?;

    Ok(())
}

/// A review opens when its first comment is submitted, inside that transaction, never
/// when the composer opens.
///
/// # Errors
///
/// Returns the `SQLite` error when reading the pointer, creating the review, or
/// writing the pointer back fails.
pub fn ensure_active(
    connection: &Connection,
    repo_path: &Path,
    now: i64,
) -> Result<ReviewId, TrunkError> {
    if let Some(id) = active(connection, repo_path)? {
        return Ok(id);
    }

    create_active(connection, repo_path, now)
}

/// # Errors
///
/// Returns the `SQLite` error when creating the review or writing the pointer fails.
pub fn create_active(
    connection: &Connection,
    repo_path: &Path,
    now: i64,
) -> Result<ReviewId, TrunkError> {
    let id = create(connection, repo_path, now)?;
    set_active(connection, repo_path, &id)?;

    Ok(id)
}

/// # Errors
///
/// Returns `not_found` when `review_id` belongs to another repo or to none,
/// `archived` when the review is archived, and the `SQLite` error when a query
/// or the write fails.
pub fn set_active_checked(
    connection: &Connection,
    repo_path: &Path,
    review_id: &ReviewId,
) -> Result<(), TrunkError> {
    belongs_to(connection, repo_path, review_id)?;
    if get(connection, review_id)?.is_some_and(|review| review.archived) {
        return Err(TrunkError::new(
            Code::Archived,
            "Unarchive this review before making it active",
        ));
    }

    set_active(connection, repo_path, review_id)
}
