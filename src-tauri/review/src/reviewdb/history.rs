use std::collections::HashMap;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::commits::Rewrite;
use super::ids::ThreadId;
use super::repo_key;
use super::statements::{Statements, by_id, placeholders};
use super::stored_commit::StoredCommit;
use crate::channel::Channel;
use crate::thread_state::ThreadState;

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct StateChange {
    pub state: ThreadState,
    pub channel: Channel,
    pub commit: Option<CommitId>,
    pub created_at: i64,
}

pub(crate) fn record(
    connection: &Connection,
    thread_id: &ThreadId,
    state: ThreadState,
    channel: Channel,
    commit: Option<CommitId>,
    now: i64,
) -> Result<(), TrunkError> {
    connection.run(
        "INSERT INTO thread_history (thread_id, state, channel, commit_oid, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![thread_id, state, channel, commit.map(StoredCommit), now],
    )?;
    Ok(())
}

/// # Errors
///
/// Returns the `SQLite` error when the read fails or a stored state or channel is one
/// this build does not know.
pub fn list_for_threads(
    connection: &Connection,
    thread_ids: &[ThreadId],
) -> Result<HashMap<ThreadId, Vec<StateChange>>, TrunkError> {
    if thread_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let rows = connection.all(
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

pub(crate) fn fix_commits_in_repo(
    connection: &Connection,
    repo_path: &Path,
) -> Result<Vec<CommitId>, TrunkError> {
    connection.all(
        "SELECT DISTINCT h.commit_oid FROM thread_history h JOIN threads t ON t.id = h.thread_id
             WHERE t.review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)
               AND h.commit_oid IS NOT NULL",
        [repo_key(repo_path)],
        |row| row.get(0).map(StoredCommit::id),
    )
}

pub(crate) fn replace_fix_commit(
    connection: &Connection,
    repo_path: &Path,
    rewrite: &Rewrite,
) -> Result<usize, TrunkError> {
    connection.run(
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
