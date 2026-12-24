//! Reviews: create, list, rename, send the held batch, archive and delete.
//!
//! `open` / `stale` / `settled` and the sent-thread count are computed from the
//! threads on every read, never stored, so no code path can desynchronise them.

mod active;
mod archive;
mod batch;
mod title;

pub use active::requested_or_active;
pub use active::{active, ensure_active, set_active, set_active_checked};
pub use archive::{archive, unarchive};
pub(crate) use batch::holds_batch;
pub use batch::send_batch;
use title::default_title;

use super::ids::ReviewId;
use super::repo_key;
use super::statements::Statements;
use rusqlite::Connection;
use serde::Serialize;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum ReviewState {
    /// A sent thread still waits on someone and points at code that is there.
    Open,
    /// Every sent thread still waiting on someone points at code that is gone.
    Stale,
    /// No sent thread waits on anyone.
    Settled,
}

/// The sent threads of a review still waiting on someone.
struct Unresolved {
    threads: i64,
    /// The ones pointing at code that is gone.
    stale: i64,
}

impl ReviewState {
    const fn of(unresolved: Unresolved) -> Self {
        if unresolved.threads == 0 {
            Self::Settled
        } else if unresolved.stale == unresolved.threads {
            Self::Stale
        } else {
            Self::Open
        }
    }
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct Review {
    pub id: ReviewId,
    pub title: String,
    pub state: ReviewState,
    /// Whether the agent may read this review through the CLI and watch: a
    /// review that was sent a thread and that the user has not put away.
    pub visible_to_agent: bool,
    /// Put away by the user: listed apart in the app and unseen by the agent.
    pub archived: bool,
    pub thread_count: i64,
    /// Threads the agent was sent, the count the CLI may print. The app shows
    /// `thread_count`, which includes the user's held threads.
    #[serde(skip)]
    pub sent_thread_count: i64,
    /// Threads still waiting on someone: sent, and open or addressed.
    pub unresolved_count: i64,
    /// Held threads and replies, which the agent receives when the user sends
    /// the batch.
    pub pending_count: i64,
    pub created_at: i64,
}

/// Every column `read_review` reads. A review reaches the agent once any thread is
/// sent, and its state comes from the sent threads alone, since a held one waits on
/// nobody until it is sent.
///
/// `unsettled` holds the sent threads `ThreadState::is_settled` says no to.
const SELECT: &str = "
    WITH unsettled AS (
        SELECT review_id, stale FROM threads
        WHERE pending = 0 AND state IN ('open', 'addressed')
    )
    SELECT r.id, r.title,
           (SELECT COUNT(*) FROM threads t WHERE t.review_id = r.id AND t.pending = 0)
               AS sent_thread_count,
           r.created_at,
           (SELECT COUNT(*) FROM threads t WHERE t.review_id = r.id) AS thread_count,
           (SELECT COUNT(*) FROM unsettled u WHERE u.review_id = r.id) AS unresolved_count,
           (SELECT COUNT(*) FROM unsettled u WHERE u.review_id = r.id AND u.stale = 1)
               AS unresolved_stale_count,
           r.archived,
           (SELECT COUNT(*) FROM threads t WHERE t.review_id = r.id AND t.pending = 1)
             + (SELECT COUNT(*) FROM replies p JOIN threads t ON t.id = p.thread_id
                WHERE t.review_id = r.id AND p.pending = 1) AS pending_count";

/// Create an empty review for `repo_path` and return its id.
///
/// # Errors
///
/// Returns the `SQLite` error when minting the id or inserting the row fails.
pub fn create(
    conn: &Connection,
    repo_path: &Path,
    title: Option<&str>,
    now: i64,
) -> Result<ReviewId, TrunkError> {
    let id = ReviewId::mint(conn)?;
    let title = title.map_or_else(|| default_title(now), ToString::to_string);

    conn.run(
        "INSERT INTO reviews (id, repo_path, title, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        rusqlite::params![&id, repo_key(repo_path), &title, now],
    )?;

    Ok(id)
}

/// Every review for `repo_path`, oldest first.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn list(conn: &Connection, repo_path: &Path) -> Result<Vec<Review>, TrunkError> {
    let sql =
        format!("{SELECT} FROM reviews r WHERE r.repo_path = ?1 ORDER BY r.created_at, r.rowid");
    conn.all(&sql, [repo_key(repo_path)], read_review)
}

/// The review with `id`, or `None` when no review has it.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn get(conn: &Connection, id: &ReviewId) -> Result<Option<Review>, TrunkError> {
    let sql = format!("{SELECT} FROM reviews r WHERE r.id = ?1");

    conn.first(&sql, [id], read_review)
}

fn read_review(row: &rusqlite::Row<'_>) -> rusqlite::Result<Review> {
    let sent_thread_count = row.get("sent_thread_count")?;
    let archived: bool = row.get("archived")?;
    let unresolved_count = row.get("unresolved_count")?;

    Ok(Review {
        id: row.get("id")?,
        title: row.get("title")?,
        state: ReviewState::of(Unresolved {
            threads: unresolved_count,
            stale: row.get("unresolved_stale_count")?,
        }),
        visible_to_agent: sent_thread_count > 0 && !archived,
        archived,
        thread_count: row.get("thread_count")?,
        sent_thread_count,
        unresolved_count,
        pending_count: row.get("pending_count")?,
        created_at: row.get("created_at")?,
    })
}

/// Retitle a review.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when the write fails.
pub fn rename(
    conn: &Connection,
    repo_path: &Path,
    id: &ReviewId,
    title: &str,
    now: i64,
) -> Result<(), TrunkError> {
    let changed = conn.run(
        "UPDATE reviews SET title = ?2, updated_at = ?3 WHERE id = ?1 AND repo_path = ?4",
        rusqlite::params![id, title, now, repo_key(repo_path)],
    )?;

    if changed == 0 {
        return Err(not_found(id));
    }

    Ok(())
}

fn not_found(id: &ReviewId) -> TrunkError {
    TrunkError::new(Code::NotFound, format!("no review with id {id}"))
}

/// The repo a review belongs to is part of its address, not just a filter: a
/// command authorized for one repo must not reach a review in another.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review of `repo_path`, and the `SQLite` error
/// when the query fails.
pub fn belongs_to(conn: &Connection, repo_path: &Path, id: &ReviewId) -> Result<(), TrunkError> {
    let found: bool = conn.one(
        "SELECT EXISTS (SELECT 1 FROM reviews WHERE id = ?1 AND repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    if !found {
        return Err(not_found(id));
    }

    Ok(())
}

/// Delete a review.
///
/// `threads`, `review_commits` and `active_review` all cascade, which is what `PRAGMA
/// foreign_keys = ON` buys. `SQLite` defaults it off, and a cascade that silently does
/// not fire leaves a dangling pointer row.
///
/// # Errors
///
/// Returns the `SQLite` error when the delete fails. Deleting a review that is
/// not there is not an error.
pub fn delete(conn: &Connection, repo_path: &Path, id: &ReviewId) -> Result<(), TrunkError> {
    conn.run(
        "DELETE FROM reviews WHERE id = ?1 AND repo_path = ?2",
        rusqlite::params![id, repo_key(repo_path)],
    )?;

    Ok(())
}

#[cfg(test)]
mod tests;
