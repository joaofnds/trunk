use std::collections::HashMap;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;
use trunk_git::error::{Code, TrunkError};

use super::ids::{ReplyId, ReviewId, ThreadId};
use super::statements::{Statements, by_id, placeholders};
use super::{repo_key, reviews};
use crate::channel::Channel;
use crate::delivery::Delivery;

#[derive(Debug, Serialize, Clone)]
pub struct Reply {
    pub id: ReplyId,
    pub thread_id: ThreadId,
    pub text: String,
    pub channel: Channel,
    pub created_at: i64,
    pub pending: bool,
    /// A human reply is seen as it is written.
    pub seen: bool,
}

/// A `thread_id` of another repository is `not_found`, never a foreign-key error from an
/// unscoped insert.
///
/// An agent reply is never held, whatever `delivery` says, since the agent has no batch
/// to send.
///
/// # Errors
///
/// Returns `not_found` when `thread_id` names no thread in `repo_path`, and
/// the `SQLite` error when minting the id or the insert fails.
pub fn add(
    connection: &Connection,
    repo_path: &Path,
    thread_id: &ThreadId,
    body: &str,
    channel: Channel,
    delivery: Delivery,
    now: i64,
) -> Result<ReplyId, TrunkError> {
    let review_id: Option<ReviewId> = connection.first(
        "SELECT review_id FROM threads
             WHERE id = ?1 AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![thread_id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    let Some(review_id) = review_id else {
        return Err(TrunkError::new(
            Code::NotFound,
            format!("no thread with id {thread_id}"),
        ));
    };

    let pending = channel == Channel::Human
        && (delivery == Delivery::Hold || reviews::holds_batch(connection, &review_id)?);
    let seen = channel == Channel::Human;
    let id = ReplyId::mint(connection)?;

    connection.run(
        "INSERT INTO replies (id, thread_id, body, channel, created_at, updated_at, pending, seen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
        rusqlite::params![&id, thread_id, body, channel, now, pending, seen],
    )?;

    Ok(id)
}

/// # Errors
///
/// Returns `not_found` when `id` names no reply in `repo_path`,
/// `not_editable` when the reply is agent-authored, and the `SQLite` error
/// when a query or the write fails.
pub fn edit(
    connection: &Connection,
    repo_path: &Path,
    id: &ReplyId,
    text: &str,
    now: i64,
) -> Result<(), TrunkError> {
    let channel: Option<Channel> = connection.first(
        "SELECT channel FROM replies
             WHERE id = ?1 AND thread_id IN (
                 SELECT id FROM threads WHERE review_id IN (
                     SELECT id FROM reviews WHERE repo_path = ?2
                 )
             )",
        rusqlite::params![id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    let Some(channel) = channel else {
        return Err(TrunkError::new(
            Code::NotFound,
            format!("no reply with id {id}"),
        ));
    };

    channel.require_editable()?;

    connection.run(
        "UPDATE replies SET body = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, text, now],
    )?;

    Ok(())
}

/// # Errors
///
/// Returns the `SQLite` error when the delete fails.
pub fn delete(connection: &Connection, repo_path: &Path, id: &ReplyId) -> Result<(), TrunkError> {
    connection.run(
        "DELETE FROM replies WHERE id = ?1
         AND thread_id IN (
             SELECT t.id FROM threads t
             JOIN reviews r ON r.id = t.review_id
             WHERE r.repo_path = ?2
         )",
        rusqlite::params![id, repo_key(repo_path)],
    )?;

    Ok(())
}

/// # Errors
///
/// Returns the `SQLite` error when the update fails.
pub fn mark_seen(
    connection: &Connection,
    repo_path: &Path,
    ids: &[ReplyId],
) -> Result<usize, TrunkError> {
    let sql = format!(
        "UPDATE replies SET seen = 1
         WHERE id IN ({}) AND seen = 0 AND channel = 'agent'
         AND thread_id IN (
             SELECT t.id FROM threads t
             JOIN reviews r ON r.id = t.review_id
             WHERE r.repo_path = ?
         )",
        placeholders(ids.len())
    );
    let repo = repo_key(repo_path);
    let repo: &dyn rusqlite::ToSql = &repo;
    let params = ids
        .iter()
        .map(|id| -> &dyn rusqlite::ToSql { id })
        .chain(std::iter::once(repo));

    connection.run(&sql, rusqlite::params_from_iter(params))
}

/// Ties within one second break on `rowid`, never `id`, since ids are random and would
/// order a pair by a coin flip.
///
/// The agent reads replies by when each last changed for it, so a held reply sent after
/// the agent answered sits after that answer and an agent never takes its own reply for
/// the newest.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn list_for_threads(
    connection: &Connection,
    thread_ids: &[ThreadId],
    reader: Channel,
) -> Result<HashMap<ThreadId, Vec<Reply>>, TrunkError> {
    if thread_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let (visible, order) = match reader {
        Channel::Human => ("", "created_at"),
        Channel::Agent => ("AND pending = 0", "MAX(created_at, updated_at)"),
    };
    let rows = connection.all(
        &format!(
            "SELECT id, thread_id, body, channel, created_at, pending, seen FROM replies
             WHERE thread_id IN ({}) {visible} ORDER BY {order}, rowid",
            placeholders(thread_ids.len())
        ),
        rusqlite::params_from_iter(thread_ids),
        |row| Ok((row.get("thread_id")?, read_reply(row)?)),
    )?;

    Ok(by_id(rows))
}

fn read_reply(row: &rusqlite::Row) -> rusqlite::Result<Reply> {
    Ok(Reply {
        id: row.get("id")?,
        thread_id: row.get("thread_id")?,
        text: row.get("body")?,
        channel: row.get("channel")?,
        created_at: row.get("created_at")?,
        pending: row.get("pending")?,
        seen: row.get("seen")?,
    })
}
