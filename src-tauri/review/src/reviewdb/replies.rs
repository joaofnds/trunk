use super::ids::{ReplyId, ReviewId, ThreadId};
use super::statements::{Statements, by_id, placeholders};
use super::{repo_key, reviews};
use crate::channel::Channel;
use crate::delivery::Delivery;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};

#[derive(Debug, Serialize, Clone)]
pub struct Reply {
    pub id: ReplyId,
    pub thread_id: ThreadId,
    pub text: String,
    pub channel: Channel,
    pub created_at: i64,
    /// Held in the review's batch, so the agent cannot see it yet.
    pub pending: bool,
    /// The app has shown it to the user. A human reply is seen as it is written.
    pub seen: bool,
}

/// Add a reply to a thread. Scoped by `repo_path`, same ownership subquery as
/// `edit`/`delete`: a `thread_id` belonging to another repo is `not_found`,
/// never a foreign-key error from an unscoped insert.
///
/// A human reply is held when `delivery` asks for it or the review already
/// holds a batch. An agent reply is never held, whatever `delivery` says,
/// since the agent has no batch to send.
///
/// # Errors
///
/// Returns `not_found` when `thread_id` names no thread in `repo_path`, and
/// the `SQLite` error when minting the id or the insert fails.
pub fn add(
    conn: &Connection,
    repo_path: &Path,
    thread_id: &ThreadId,
    body: &str,
    channel: Channel,
    delivery: Delivery,
    now: i64,
) -> Result<ReplyId, TrunkError> {
    let review_id: Option<ReviewId> = conn.first(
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
        && (delivery == Delivery::Hold || reviews::holds_batch(conn, &review_id)?);
    let seen = channel == Channel::Human;
    let id = ReplyId::mint(conn)?;

    conn.run(
        "INSERT INTO replies (id, thread_id, body, channel, created_at, updated_at, pending, seen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
        rusqlite::params![&id, thread_id, body, channel, now, pending, seen],
    )?;

    Ok(id)
}

/// Update a reply's text.
///
/// Same refusal shape as `threads::edit`: agent-attributed text is not editable from
/// the UI (`not_editable`), publication gates nothing here (criterion 4), and a missing
/// id is `not_found`.
///
/// # Errors
///
/// Returns `not_found` when `id` names no reply in `repo_path`,
/// `not_editable` when the reply is agent-authored, and the `SQLite` error
/// when a query or the write fails.
pub fn edit(
    conn: &Connection,
    repo_path: &Path,
    id: &ReplyId,
    text: &str,
    now: i64,
) -> Result<(), TrunkError> {
    let channel: Option<Channel> = conn.first(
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

    conn.run(
        "UPDATE replies SET body = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, text, now],
    )?;

    Ok(())
}

/// Remove a reply, whichever channel wrote it.
///
/// A missing id, or one belonging to another repository, is an idempotent no-op.
///
/// # Errors
///
/// Returns the `SQLite` error when the delete fails.
pub fn delete(conn: &Connection, repo_path: &Path, id: &ReplyId) -> Result<(), TrunkError> {
    conn.run(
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

/// Record that the app showed the user these agent replies.
///
/// Returns how many were not seen before. Ids from another repository, human
/// replies, and replies already seen change nothing, so a repeat returns 0.
///
/// # Errors
///
/// Returns the `SQLite` error when the update fails.
pub fn mark_seen(
    conn: &Connection,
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
    let params = ids
        .iter()
        .map(|id| id as &dyn rusqlite::ToSql)
        .chain(std::iter::once(&repo as &dyn rusqlite::ToSql));

    conn.run(&sql, rusqlite::params_from_iter(params))
}

/// Every reply for a set of threads that `reader` may see, keyed by thread id: one
/// query over an `IN` list rather than N+1. The agent never sees a held reply.
///
/// Within each thread, replies are oldest first; ties within one second break on
/// `rowid`, never `id`: ids are random, so a same-second pair would sort by a coin flip
/// — permanently, since the order is deterministic once written. The reviewer reads
/// them in the order written. The agent reads them by when each last changed for it,
/// written, sent or edited, the clock `threads::last_action` counts by, so a held
/// reply sent after the agent answered sits after that answer and an agent never takes
/// its own reply for the newest.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn list_for_threads(
    conn: &Connection,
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
    let rows = conn.all(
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
