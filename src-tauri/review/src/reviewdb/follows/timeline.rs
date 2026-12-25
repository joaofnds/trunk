//! The follows a thread's timeline shows.

use super::super::ids::ThreadId;
use crate::reviewdb::statements::{Statements, by_id, placeholders};
use crate::reviewdb::stored_commit::StoredCommit;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

/// One follow as a thread's timeline shows it: the commit it left, the copy it
/// moved to, and when.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
#[ts(rename = "ThreadFollow")]
pub struct Followed {
    pub from: CommitId,
    pub to: CommitId,
    pub created_at: i64,
}

/// The follows of each thread named, oldest first. A thread that never
/// followed has no entry.
///
/// # Errors
///
/// Returns the `SQLite` error when the read fails.
pub fn list_for_threads(
    conn: &Connection,
    thread_ids: &[ThreadId],
) -> Result<HashMap<ThreadId, Vec<Followed>>, TrunkError> {
    if thread_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let rows = conn.all(
        &format!(
            "SELECT thread_id, from_oid, to_oid, created_at FROM thread_follows
             WHERE thread_id IN ({}) ORDER BY created_at, rowid",
            placeholders(thread_ids.len())
        ),
        rusqlite::params_from_iter(thread_ids),
        |row| {
            Ok((
                row.get("thread_id")?,
                Followed {
                    from: row.get("from_oid").map(StoredCommit::id)?,
                    to: row.get("to_oid").map(StoredCommit::id)?,
                    created_at: row.get("created_at")?,
                },
            ))
        },
    )?;

    Ok(by_id(rows))
}
