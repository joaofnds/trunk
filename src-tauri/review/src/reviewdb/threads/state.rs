use super::super::ids::ThreadId;
use super::not_found;
use crate::channel::Channel;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::{history, repo_key};
use crate::thread_state::ThreadState;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

/// Move a thread's state, enforcing `ThreadState::transition` inside the same
/// read-then-write pass.
///
/// A missing id is `not_found`, matching `edit`'s convention: state changes target by
/// id, never by list position.
///
/// # Errors
///
/// Returns `not_found` when `id` names no thread in `repo_path`,
/// `illegal_transition` when `channel` may not make that move, and the
/// `SQLite` error when a query or the write fails.
pub fn set_state(
    conn: &Connection,
    repo_path: &Path,
    id: &ThreadId,
    next: ThreadState,
    channel: Channel,
    now: i64,
) -> Result<(), TrunkError> {
    set_state_at_commit(conn, repo_path, id, next, channel, None, now)
}

/// `set_state`, naming the commit the change rests on, as an agent's addressed
/// claim names its fix. The change and the commit go into the thread's history.
///
/// # Errors
///
/// As `set_state`.
pub fn set_state_at_commit(
    conn: &Connection,
    repo_path: &Path,
    id: &ThreadId,
    next: ThreadState,
    channel: Channel,
    commit: Option<CommitId>,
    now: i64,
) -> Result<(), TrunkError> {
    let current: Option<ThreadState> = conn.first(
        "SELECT state FROM threads
             WHERE id = ?1 AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    let Some(current) = current else {
        return Err(not_found(id));
    };

    let next = current.transition(next, channel)?;

    conn.run(
        "UPDATE threads SET state = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, next, now],
    )?;
    history::record(conn, id, next, channel, commit, now)?;

    Ok(())
}

/// The channel of the thread's latest action an agent can see.
///
/// The actions are its comment, a sent reply, a state change, and the
/// reviewer's edit or send of a held thread or reply. An edit or a send moves
/// `updated_at` without a history row, so an `updated_at` that matches no
/// state change is the reviewer's. On a tie the reviewer's action wins,
/// because an extra answer costs less than a lost one.
///
/// # Errors
///
/// Returns `not_found` when `id` names no thread, and the `SQLite` error when
/// the read fails.
pub fn last_action(conn: &Connection, id: &ThreadId) -> Result<Channel, TrunkError> {
    let channel: Option<Channel> = conn
        .first(
            "SELECT channel FROM (
                 SELECT channel, created_at AS at FROM threads WHERE id = ?1
                 UNION ALL
                 SELECT 'human', updated_at FROM threads WHERE id = ?1
                     AND updated_at NOT IN (SELECT created_at FROM thread_history WHERE thread_id = ?1)
                 UNION ALL
                 SELECT channel, created_at FROM thread_history WHERE thread_id = ?1
                 UNION ALL
                 SELECT channel, MAX(created_at, updated_at) FROM replies
                     WHERE thread_id = ?1 AND pending = 0
             )
             ORDER BY at DESC, channel = 'human' DESC
             LIMIT 1",
            [id],
            |row| row.get(0),
        )?;

    let Some(channel) = channel else {
        return Err(not_found(id));
    };

    Ok(channel)
}
