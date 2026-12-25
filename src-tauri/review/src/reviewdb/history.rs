//! A thread's history: every state change it went through.
//!
//! Each change keeps who made it and when, and for an agent's addressed claim
//! the commit it names as the fix. The card draws these between the replies,
//! so a reader sees that the agent claimed a fix in a3f9c21 before the
//! reviewer confirmed it.
//!
//! Each row is written by `threads::set_state` in the same transaction as the
//! state it records, so a refused or rolled-back change leaves no row, and a
//! thread's deletion cascades to its history.

use super::commits::Rewrite;
use super::ids::ThreadId;
use super::repo_key;
use super::statements::{Statements, by_id, placeholders};
use super::stored_commit::StoredCommit;
use crate::channel::Channel;
use crate::thread_state::ThreadState;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct StateChange {
    pub state: ThreadState,
    pub channel: Channel,
    /// The commit an agent named as the fix when it claimed addressed.
    pub commit: Option<CommitId>,
    pub created_at: i64,
}

/// Record that `thread_id` moved to `state`.
pub(crate) fn record(
    conn: &Connection,
    thread_id: &ThreadId,
    state: ThreadState,
    channel: Channel,
    commit: Option<CommitId>,
    now: i64,
) -> Result<(), TrunkError> {
    conn.run(
        "INSERT INTO thread_history (thread_id, state, channel, commit_oid, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![thread_id, state, channel, commit.map(StoredCommit), now],
    )?;
    Ok(())
}

/// The history of each thread named, oldest first. A thread with no state
/// change has no entry.
///
/// # Errors
///
/// Returns the `SQLite` error when the read fails or a stored state or channel is one
/// this build does not know.
pub fn list_for_threads(
    conn: &Connection,
    thread_ids: &[ThreadId],
) -> Result<HashMap<ThreadId, Vec<StateChange>>, TrunkError> {
    if thread_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let rows = conn.all(
        &format!(
            "SELECT thread_id, state, channel, commit_oid, created_at FROM thread_history
             WHERE thread_id IN ({}) ORDER BY created_at, rowid",
            placeholders(thread_ids.len())
        ),
        rusqlite::params_from_iter(thread_ids),
        |row| {
            Ok((
                row.get("thread_id")?,
                StateChange {
                    state: row.get("state")?,
                    channel: row.get("channel")?,
                    commit: row
                        .get::<_, Option<StoredCommit>>("commit_oid")?
                        .map(StoredCommit::id),
                    created_at: row.get("created_at")?,
                },
            ))
        },
    )?;

    Ok(by_id(rows))
}

/// Every commit a fix claim in the repository names, archived reviews included.
pub(crate) fn fix_commits_in_repo(
    conn: &Connection,
    repo_path: &Path,
) -> Result<Vec<CommitId>, TrunkError> {
    conn.all(
        "SELECT DISTINCT h.commit_oid FROM thread_history h JOIN threads t ON t.id = h.thread_id
             WHERE t.review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)
               AND h.commit_oid IS NOT NULL",
        [repo_key(repo_path)],
        |row| row.get(0).map(StoredCommit::id),
    )
}

/// Point each fix claim in the repository that names the replaced commit at
/// its copy. Returns how many claims changed.
pub(crate) fn replace_fix_commit(
    conn: &Connection,
    repo_path: &Path,
    rewrite: &Rewrite,
) -> Result<usize, TrunkError> {
    conn.run(
        "UPDATE thread_history SET commit_oid = ?3
         WHERE commit_oid = ?2
           AND thread_id IN (SELECT id FROM threads WHERE review_id IN
               (SELECT id FROM reviews WHERE repo_path = ?1))",
        rusqlite::params![
            repo_key(repo_path),
            StoredCommit(rewrite.from),
            StoredCommit(rewrite.to)
        ],
    )
}
