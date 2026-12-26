//! The per-review commit set.
//!
//! Each member row stores the commit's subject at add time: the doc renders
//! from stored rows with no repository open, and a commit that gc later
//! collects keeps the subject it was added under.
//! A member a rebase or amend rewrites takes its copy's oid and subject.

use super::ids::ReviewId;
use super::repo_key;
use super::statements::Statements;
use super::stored_commit::StoredCommit;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewCommit {
    pub oid: CommitId,
    pub subject: String,
}

/// Union `members` into the review's set, preserving the order they arrive in and
/// leaving anything already there untouched, its stored subject included.
///
/// Each member is a statement of its own, so the caller holds one transaction over them
/// all.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn seed(
    conn: &Connection,
    review_id: &ReviewId,
    members: &[ReviewCommit],
) -> Result<(), TrunkError> {
    let mut next = next_position(conn, review_id)?;

    for member in members {
        let inserted = conn.run(
            "INSERT OR IGNORE INTO review_commits (review_id, oid, position, subject)
                 VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![review_id, StoredCommit(member.oid), next, member.subject],
        )?;
        if inserted > 0 {
            next += 1;
        }
    }

    Ok(())
}

/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn remove(conn: &Connection, review_id: &ReviewId, oid: CommitId) -> Result<(), TrunkError> {
    conn.run(
        "DELETE FROM review_commits WHERE review_id = ?1 AND oid = ?2",
        rusqlite::params![review_id, StoredCommit(oid)],
    )?;

    Ok(())
}

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn list(conn: &Connection, review_id: &ReviewId) -> Result<Vec<ReviewCommit>, TrunkError> {
    conn.all(
        "SELECT oid, subject FROM review_commits WHERE review_id = ?1 ORDER BY position",
        [review_id],
        |row| {
            Ok(ReviewCommit {
                oid: row.get(0).map(StoredCommit::id)?,
                subject: row.get(1)?,
            })
        },
    )
}

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub(crate) fn threaded(
    conn: &Connection,
    review_id: &ReviewId,
) -> Result<Vec<CommitId>, TrunkError> {
    conn.all(
        "SELECT commit_oid FROM threads
             WHERE review_id = ?1 AND commit_oid IS NOT NULL
             GROUP BY commit_oid
             ORDER BY MIN(created_at), MIN(rowid)",
        [review_id],
        |row| row.get(0).map(StoredCommit::id),
    )
}

fn next_position(conn: &Connection, review_id: &ReviewId) -> Result<i64, TrunkError> {
    conn.one(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM review_commits WHERE review_id = ?1",
        [review_id],
        |row| row.get(0),
    )
}

pub(crate) struct Rewrite {
    pub from: CommitId,
    pub to: CommitId,
    pub subject: String,
}

pub(crate) fn in_repo(conn: &Connection, repo_path: &Path) -> Result<Vec<CommitId>, TrunkError> {
    conn.all(
        "SELECT DISTINCT oid FROM review_commits
             WHERE review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        [repo_key(repo_path)],
        |row| row.get(0).map(StoredCommit::id),
    )
}

/// Put the copy in the place of the commit it replaced in each of the
/// repository's commit sets. Returns how many rows changed.
///
/// The member takes the copy's subject. A set that already holds the copy drops
/// the original rather than listing the commit twice.
pub(crate) fn replace_in_repo(
    conn: &Connection,
    repo_path: &Path,
    rewrite: &Rewrite,
) -> Result<usize, TrunkError> {
    let repo = repo_key(repo_path);
    let dropped = conn.run(
        "DELETE FROM review_commits
             WHERE oid = ?2
               AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)
               AND review_id IN (SELECT review_id FROM review_commits WHERE oid = ?3)",
        rusqlite::params![repo, StoredCommit(rewrite.from), StoredCommit(rewrite.to)],
    )?;
    let replaced = conn.run(
        "UPDATE review_commits SET oid = ?3, subject = ?4
             WHERE oid = ?2
               AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        rusqlite::params![
            repo,
            StoredCommit(rewrite.from),
            StoredCommit(rewrite.to),
            rewrite.subject
        ],
    )?;

    Ok(dropped + replaced)
}
