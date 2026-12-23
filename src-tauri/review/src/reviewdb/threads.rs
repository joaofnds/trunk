//! Threads: the persisted form of today's comments — root text plus anchor, now
//! carrying a state and a channel.
//!
//! `ThreadState::transition` (`crate::types`) is the single place the state matrix
//! (spec §2) is enforced; every writer of `threads.state` goes through it via
//! `set_state`.

use super::ids::{self, IdKind};
use super::replies::{self, Reply};
use super::statements::Statements;
use super::{anchor, repo_key, reviews};
use crate::types::{Anchor, Channel, ContentPin, Delivery, Source, ThreadState};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};

#[derive(Debug, Serialize, Clone)]
pub struct Thread {
    pub id: String,
    pub review_id: String,
    pub text: String,
    pub anchor: Option<Anchor>,
    pub commit_oid: Option<String>,
    pub cached_excerpt: Option<String>,
    pub state: ThreadState,
    pub stale: bool,
    pub channel: Channel,
    pub content_pin: Option<ContentPin>,
    /// Where the pinned block currently sits: written at insert from the range
    /// the user selected, and rewritten by every stale pass. `None` for a thread
    /// that carries no pin, for one whose block the file has lost, and for one
    /// written before the insert stored it, until a pass fills it in.
    pub resolved_start_line: Option<u32>,
    /// Wall-clock seconds when the root comment was submitted.
    pub created_at: i64,
    /// Held in the review's batch, so the agent cannot see it yet.
    pub pending: bool,
    /// About the whole file rather than the lines its anchor spans.
    pub whole_file: bool,
}

pub struct NewThread {
    pub text: String,
    pub anchor: Option<Anchor>,
    pub commit_oid: Option<String>,
    pub content_pin: Option<ContentPin>,
    pub cached_excerpt: Option<String>,
    pub delivery: Delivery,
    /// Keeps no excerpt: a comment on a whole file is never shown its code.
    pub whole_file: bool,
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
    review_id: &str,
    new: NewThread,
    now: i64,
) -> Result<String, TrunkError> {
    let pending = new.delivery == Delivery::Hold || reviews::holds_batch(conn, review_id)?;
    let id = ids::mint_unique(conn, IdKind::Thread)?;
    let target = match new.content_pin.as_ref() {
        Some(pin) => anchor::Target::CurrentFile(pin),
        None => anchor::target_of(new.anchor.as_ref(), new.commit_oid.as_deref()),
    };
    let cols = anchor::to_columns(&target);
    let excerpt = if new.whole_file {
        None
    } else {
        new.cached_excerpt
    };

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
            new.content_pin.as_ref().map(|p| p.block.clone()),
            new.content_pin.as_ref().map(|p| p.ordinal),
            new.content_pin.as_ref().map(|p| p.start_line),
            now,
            pending,
            new.whole_file,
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
    review_id: &str,
    reader: Channel,
) -> Result<Vec<Thread>, TrunkError> {
    let visible = match reader {
        Channel::Human => "",
        Channel::Agent => "AND pending = 0",
    };
    // rowid, never id: ids are random, so two threads inside one second would
    // sort by a coin flip — permanently, since the order is deterministic.
    let sql = format!("{SELECT} WHERE review_id = ?1 {visible} ORDER BY created_at, rowid");
    conn.all(&sql, [review_id], read_thread)
}

/// Each of the review's threads paired with its replies, fetched in one query.
///
/// Callers no longer hand-drain the reply map themselves — a call site that forgot
/// `unwrap_or_default()` on a no-reply thread would panic or silently drop replies.
///
/// # Errors
///
/// Returns whatever reading the threads or their replies returns.
pub fn list_with_replies(
    conn: &Connection,
    review_id: &str,
    reader: Channel,
) -> Result<Vec<(Thread, Vec<Reply>)>, TrunkError> {
    let threads = list_for_review(conn, review_id, reader)?;
    let thread_ids: Vec<String> = threads.iter().map(|t| t.id.clone()).collect();
    let mut replies_by_thread = replies::list_for_threads(conn, &thread_ids, reader)?;

    Ok(threads
        .into_iter()
        .map(|t| {
            let replies = replies_by_thread.remove(&t.id).unwrap_or_default();
            (t, replies)
        })
        .collect())
}

/// Every line of a diff excerpt carries a `+`, `-` or space prefix, so an empty
/// one belongs to no diff. Captures before 2026-10-06 kept libgit2's newline on
/// each line and joined them with another, which left one after every line;
/// dropping them here mends those rows for every reader without a migration.
fn drop_empty_lines(excerpt: String) -> String {
    excerpt
        .split('\n')
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines a full-file excerpt's skipped-lines marker stands for, in the form
/// `full-file-anchor.ts` writes it, or `None` for a line of code.
fn gap_length(line: &str) -> Option<u32> {
    line.strip_prefix("… ")?
        .strip_suffix(" lines unchanged …")?
        .parse()
        .ok()
}

/// The full-file form of the same mend. An empty line here can be the file's
/// own, so the doubled shape is told apart by the range: undoubling is kept
/// only when it, and not the excerpt as stored, covers exactly the anchored
/// lines. Each code line of a doubled capture is followed by an empty one,
/// while a skipped-lines marker never carried a newline of its own.
fn undouble_full_file(excerpt: String, anchor: &Anchor) -> String {
    let lines: Vec<&str> = excerpt.split('\n').collect();
    let covers = |lines: &[&str]| -> u64 {
        lines
            .iter()
            .map(|line| u64::from(gap_length(line).unwrap_or(1)))
            .sum()
    };
    let Some(anchored) = (u64::from(anchor.end_line) + 1).checked_sub(u64::from(anchor.start_line))
    else {
        return excerpt;
    };
    if covers(&lines) == anchored {
        return excerpt;
    }

    let mut undoubled = Vec::with_capacity(lines.len() / 2);
    let mut rest = lines.as_slice();
    while let Some((&line, after)) = rest.split_first() {
        undoubled.push(line);
        rest = match after.split_first() {
            _ if gap_length(line).is_some() => after,
            Some((&"", after_newline)) => after_newline,
            _ => return excerpt,
        };
    }
    if covers(&undoubled) == anchored {
        undoubled.join("\n")
    } else {
        excerpt
    }
}

fn read_thread(row: &rusqlite::Row<'_>) -> rusqlite::Result<Thread> {
    let place = anchor::from_row(row)?;
    let stored_excerpt: Option<String> = row.get("excerpt")?;
    let cached_excerpt = match &place.anchor {
        Some(anchor) if anchor.source == Source::Diff => stored_excerpt.map(drop_empty_lines),
        Some(anchor) => stored_excerpt.map(|excerpt| undouble_full_file(excerpt, anchor)),
        None => stored_excerpt,
    };

    Ok(Thread {
        id: row.get("id")?,
        review_id: row.get("review_id")?,
        text: row.get("body")?,
        cached_excerpt,
        state: row.get("state")?,
        stale: row.get("stale")?,
        channel: row.get("channel")?,
        anchor: place.anchor,
        commit_oid: place.commit_oid,
        content_pin: read_pin(row)?,
        resolved_start_line: row.get("resolved_start_line")?,
        created_at: row.get("created_at")?,
        pending: row.get("pending")?,
        whole_file: row.get("whole_file")?,
    })
}

/// The content pin, present exactly when the row carries a pinned block. The
/// file path and display range live in the shared anchor columns, so a
/// current-file row reads its path from there.
fn read_pin(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<ContentPin>> {
    let Some(block) = row.get("pin_block")? else {
        return Ok(None);
    };

    Ok(Some(ContentPin {
        file_path: row.get("file_path")?,
        block,
        ordinal: row.get::<_, Option<u32>>("pin_ordinal")?.unwrap_or(0),
        start_line: row.get::<_, Option<u32>>("start_line")?.unwrap_or(0),
        end_line: row.get::<_, Option<u32>>("end_line")?.unwrap_or(0),
    }))
}

/// Every distinct commit oid the repo's threads anchor to, across every review.
/// The sweep's other half: a pin whose oid is absent here is unanchored.
///
/// Scoped by repo because one database holds every repo: without the
/// `repo_path` clause another repo's thread would keep this repo's pin alive
/// on an oid collision.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn anchored_oids(conn: &Connection, repo_path: &Path) -> Result<HashSet<String>, TrunkError> {
    let oids = conn.all(
        "SELECT DISTINCT commit_oid FROM threads
             WHERE commit_oid IS NOT NULL
               AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        [repo_key(repo_path)],
        |row| row.get(0),
    )?;

    Ok(oids.into_iter().collect())
}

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
    id: &str,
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
    id: &str,
    next: ThreadState,
    channel: Channel,
    commit: Option<&str>,
    now: i64,
) -> Result<(), TrunkError> {
    let current: Option<ThreadState> = conn.first(
        "SELECT state FROM threads
             WHERE id = ?1 AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    let Some(current) = current else {
        return Err(TrunkError::new(
            Code::NotFound,
            format!("no thread with id {id}"),
        ));
    };

    let next = current.transition(next, channel)?;

    conn.run(
        "UPDATE threads SET state = ?2, updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, next, now],
    )?;
    super::history::record(conn, id, next, channel, commit, now)?;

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
pub fn last_action(conn: &Connection, id: &str) -> Result<Channel, TrunkError> {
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
        return Err(TrunkError::new(
            Code::NotFound,
            format!("no thread with id {id}"),
        ));
    };

    Ok(channel)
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
    id: &str,
    text: &str,
    now: i64,
) -> Result<(), TrunkError> {
    let channel: Option<Channel> = conn.first(
        "SELECT channel FROM threads
             WHERE id = ?1 AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
        |row| row.get(0),
    )?;

    super::require_human(channel, || {
        TrunkError::new(Code::NotFound, format!("no thread with id {id}"))
    })?;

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
pub fn delete(conn: &Connection, repo_path: &Path, id: &str) -> Result<(), TrunkError> {
    conn.run(
        "DELETE FROM threads WHERE id = ?1
         AND review_id IN (SELECT id FROM reviews WHERE repo_path = ?2)",
        rusqlite::params![id, repo_key(repo_path)],
    )?;

    Ok(())
}
