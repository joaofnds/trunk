//! Reviews: create, list, rename, send the held batch, archive and delete.
//!
//! `open` / `stale` / `settled` and the sent-thread count are computed from the
//! threads on every read, never stored, so no code path can desynchronise them.

mod active;

pub use active::{active, ensure_active, requested_or_active, set_active, set_active_checked};

use super::ids::{self, IdKind};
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

impl ReviewState {
    /// The state of a review with `unresolved` sent threads still waiting on someone,
    /// `stale` of them pointing at code that is gone.
    const fn of(unresolved: i64, stale: i64) -> Self {
        if unresolved == 0 {
            Self::Settled
        } else if stale == unresolved {
            Self::Stale
        } else {
            Self::Open
        }
    }
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct Review {
    pub id: String,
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
) -> Result<String, TrunkError> {
    let id = ids::mint_unique(conn, IdKind::Review)?;
    let title = title.map_or_else(|| default_title(now), ToString::to_string);

    conn.run(
        "INSERT INTO reviews (id, repo_path, title, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        rusqlite::params![&id, repo_key(repo_path), &title, now],
    )?;

    Ok(id)
}

/// The ISO date the review was opened, e.g. `Review 2026-08-12`. The short id
/// stays out of it, since every place that shows a title prints the id beside it.
#[must_use]
pub fn default_title(now: i64) -> String {
    format!("Review {}", iso_date(now))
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
pub fn get(conn: &Connection, id: &str) -> Result<Option<Review>, TrunkError> {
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
        state: ReviewState::of(unresolved_count, row.get("unresolved_stale_count")?),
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
    id: &str,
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

/// The repo a review belongs to is part of its address, not just a filter: a
/// command authorized for one repo must not reach a review in another.
fn not_found(id: &str) -> TrunkError {
    TrunkError::new(Code::NotFound, format!("no review with id {id}"))
}

fn belongs_to(conn: &Connection, repo_path: &Path, id: &str) -> Result<(), TrunkError> {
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

/// Hand every held thread and reply in the review to the agent.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a write fails.
pub fn send_batch(
    conn: &Connection,
    repo_path: &Path,
    id: &str,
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
pub fn holds_batch(conn: &Connection, id: &str) -> Result<bool, TrunkError> {
    conn.one(
        "SELECT EXISTS (SELECT 1 FROM threads WHERE review_id = ?1 AND pending = 1)
             OR EXISTS (SELECT 1 FROM replies p JOIN threads t ON t.id = p.thread_id
                        WHERE t.review_id = ?1 AND p.pending = 1)",
        [id],
        |row| row.get(0),
    )
}

/// Put a review away. Archiving the active review clears the repo's pointer,
/// so the next comment opens a fresh review rather than landing in one the
/// user put away.
///
/// # Errors
///
/// Returns `not_found` when `id` names no review in `repo_path`, and the
/// `SQLite` error when a query or the write fails.
pub fn archive(conn: &Connection, repo_path: &Path, id: &str, now: i64) -> Result<(), TrunkError> {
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
    id: &str,
    now: i64,
) -> Result<(), TrunkError> {
    set_archived(conn, repo_path, id, false, now)
}

fn set_archived(
    conn: &Connection,
    repo_path: &Path,
    id: &str,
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
pub fn delete(conn: &Connection, repo_path: &Path, id: &str) -> Result<(), TrunkError> {
    conn.run(
        "DELETE FROM reviews WHERE id = ?1 AND repo_path = ?2",
        rusqlite::params![id, repo_key(repo_path)],
    )?;

    Ok(())
}

/// The civil date of a unix timestamp, UTC. Hinnant's `civil_from_days`, which
/// is the whole of what the default title needs, and no reason to take a date
/// dependency.
fn iso_date(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;

    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests;
