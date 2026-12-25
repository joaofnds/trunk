//! A thread: the comment that started it, where it is anchored, its state and
//! who wrote it.

mod excerpt;
mod state;

pub use state::{last_action, set_state, set_state_at_commit};

use super::anchor::{self, Columns};
use super::ids::{ReviewId, ThreadId};
use super::replies::{self, Reply};
use super::statements::Statements;
use super::stored_commit::StoredCommit;
use super::{repo_key, reviews};
use crate::anchor::Source;
use crate::channel::Channel;
use crate::delivery::Delivery;
use crate::target::Target;
use crate::thread_state::ThreadState;
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};

#[derive(Debug, Clone)]
pub struct Thread {
    pub id: ThreadId,
    pub review_id: ReviewId,
    pub text: String,
    pub target: Target,
    pub cached_excerpt: Option<String>,
    pub state: ThreadState,
    pub stale: bool,
    pub channel: Channel,
    /// Where the pinned block currently sits: written at insert from the range
    /// the user selected, and rewritten by every stale pass. `None` for a thread
    /// that carries no pin, for one whose block the file has lost, and for one
    /// written before the insert stored it, until a pass fills it in.
    pub resolved_start_line: Option<u32>,
    /// Wall-clock seconds when the root comment was submitted.
    pub created_at: i64,
    /// Held in the review's batch, so the agent cannot see it yet.
    pub pending: bool,
}

/// A comment to start a thread with.
#[derive(Debug)]
pub struct NewThread {
    pub text: String,
    pub target: Target,
    /// Dropped from a thread about a whole file, which is never shown its code.
    pub cached_excerpt: Option<String>,
    pub delivery: Delivery,
}

const SELECT: &str = "
    SELECT id, review_id, body, excerpt, state, stale, channel,
           anchor_kind, commit_oid, file_path, source, side, start_line, end_line,
           pin_block, pin_ordinal, resolved_start_line, created_at, pending,
           whole_file
    FROM threads";

/// Add a thread to a review and return its id.
///
/// # Errors
///
/// Returns the `SQLite` error when minting the id or inserting the row fails.
pub fn insert(
    conn: &Connection,
    review_id: &ReviewId,
    new: NewThread,
    now: i64,
) -> Result<ThreadId, TrunkError> {
    let pending = new.delivery == Delivery::Hold || reviews::holds_batch(conn, review_id)?;
    let id = ThreadId::mint(conn)?;
    let cols = Columns::of(&new.target);
    let pin = new.target.content_pin();
    let whole_file = new.target.is_whole_file();
    let excerpt = if whole_file { None } else { new.cached_excerpt };

    conn.run(
        &format!(
            "INSERT INTO threads (id, review_id, body, channel, state, stale, excerpt,
                                  {}, pin_block, pin_ordinal, resolved_start_line,
                                  created_at, updated_at, pending, whole_file)
             VALUES (?1, ?2, ?3, ?4, 'open', 0, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16, ?16, ?17, ?18)",
            anchor::COLUMNS
        ),
        rusqlite::params![
            &id,
            review_id,
            &new.text,
            Channel::Human,
            excerpt,
            cols.kind,
            cols.commit_oid,
            cols.file_path,
            cols.source,
            cols.side,
            cols.start_line,
            cols.end_line,
            pin.map(|pin| &pin.block),
            pin.map(|pin| pin.ordinal),
            pin.map(|pin| pin.start_line),
            now,
            pending,
            whole_file,
        ],
    )?;

    Ok(id)
}

/// The review's threads as `reader` may see them, oldest first: the agent
/// never sees a held thread.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails or a row's state or channel is not
/// one this build knows.
pub fn list_for_review(
    conn: &Connection,
    review_id: &ReviewId,
    reader: Channel,
) -> Result<Vec<Thread>, TrunkError> {
    let visible = match reader {
        Channel::Human => "",
        Channel::Agent => "AND pending = 0",
    };
    // rowid, never id: ids are random, so two threads inside one second would
    // sort by a coin flip, and stay that way.
    let sql = format!("{SELECT} WHERE review_id = ?1 {visible} ORDER BY created_at, rowid");
    conn.all(&sql, [review_id], read_thread)
}

/// Each of the review's threads paired with its replies, fetched in one query.
///
/// # Errors
///
/// Returns whatever reading the threads or their replies returns.
pub fn list_with_replies(
    conn: &Connection,
    review_id: &ReviewId,
    reader: Channel,
) -> Result<Vec<(Thread, Vec<Reply>)>, TrunkError> {
    let threads = list_for_review(conn, review_id, reader)?;
    let thread_ids: Vec<ThreadId> = threads.iter().map(|t| t.id.clone()).collect();
    let mut replies_by_thread = replies::list_for_threads(conn, &thread_ids, reader)?;

    Ok(threads
        .into_iter()
        .map(|t| {
            let replies = replies_by_thread.remove(&t.id).unwrap_or_default();
            (t, replies)
        })
        .collect())
}

fn read_thread(row: &rusqlite::Row<'_>) -> rusqlite::Result<Thread> {
    let target = anchor::from_row(row)?;
    let stored_excerpt: Option<String> = row.get("excerpt")?;
    let cached_excerpt = match target.anchor() {
        Some(anchor) if anchor.lines.source == Source::Diff => {
            stored_excerpt.map(excerpt::drop_empty_lines)
        }
        Some(anchor) => stored_excerpt.map(|excerpt| excerpt::undouble_full_file(excerpt, anchor)),
        None => stored_excerpt,
    };

    Ok(Thread {
        id: row.get("id")?,
        review_id: row.get("review_id")?,
        text: row.get("body")?,
        target,
        cached_excerpt,
        state: row.get("state")?,
        stale: row.get("stale")?,
        channel: row.get("channel")?,
        resolved_start_line: row.get("resolved_start_line")?,
        created_at: row.get("created_at")?,
        pending: row.get("pending")?,
    })
}

/// Every distinct commit oid the repo's threads anchor to, across every review.
/// The sweep's other half: a pin whose oid is absent here is unanchored.
///
/// Scoped by repo because one database holds every repo: without the
/// `repo_path` clause another repo's thread would keep this repo's pin alive
/// on an oid collision.
pub(crate) fn anchored_oids(
    conn: &Connection,
    repo_path: &Path,
) -> Result<HashSet<CommitId>, TrunkError> {
    let oids = conn.all(
        "SELECT DISTINCT commit_oid FROM threads
             WHERE commit_oid IS NOT NULL
               AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        [repo_key(repo_path)],
        |row| row.get(0).map(StoredCommit::id),
    )?;

    Ok(oids.into_iter().collect())
}

/// Human-authored text is editable at any time, in any review, sent or held.
///
/// Refusing an agent-authored edit with `not_editable`, distinct from `not_found`,
/// means an agent-authored id is never indistinguishable from a missing one. Edits
/// target by id, never by list position.
///
/// # Errors
///
/// Returns `not_found` when `id` names no thread in `repo_path`,
/// `not_editable` when the thread is agent-authored, and the `SQLite` error
/// when a query or the write fails.
pub fn edit(
    conn: &Connection,
    repo_path: &Path,
    id: &ThreadId,
    text: &str,
    now: i64,
) -> Result<(), TrunkError> {
    let channel: Option<Channel> = conn.first(
        "SELECT channel FROM threads
             WHERE id = ?1 AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    let Some(channel) = channel else {
        return Err(not_found(id));
    };
    channel.require_editable()?;

    conn.run(
        "UPDATE threads SET body = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, text, now],
    )?;

    Ok(())
}

/// A missing id, or one belonging to another repository, is an idempotent no-op, so a
/// double-delete or a stale id from another window never errors.
///
/// # Errors
///
/// Returns the `SQLite` error when the delete fails.
pub fn delete(conn: &Connection, repo_path: &Path, id: &ThreadId) -> Result<(), TrunkError> {
    conn.run(
        "DELETE FROM threads WHERE id = ?1
         AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
    )?;

    Ok(())
}

fn not_found(id: &ThreadId) -> TrunkError {
    TrunkError::new(Code::NotFound, format!("no thread with id {id}"))
}
