//! Moving one thread to the commit that replaced its own.

use super::super::ids::ThreadId;
use crate::anchor::Side;
use crate::reviewdb::anchor;
use crate::reviewdb::repo_key;
use crate::reviewdb::stale::SnapshotStanding;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::stored_commit::StoredCommit;
use crate::target::{Scope, Target};
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

/// The first and last line of a range, both in it, numbered from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineRange {
    pub(crate) start: u32,
    pub(crate) end: u32,
}

/// Where a diff thread sits within one commit.
#[derive(Clone)]
pub(crate) struct Lines {
    pub(crate) file_path: String,
    pub(crate) side: Side,
    pub(crate) scope: Scope,
    pub(crate) range: LineRange,
}

impl Lines {
    /// A thread on a commit as a whole has none.
    pub(crate) fn of(target: Target) -> Option<Self> {
        let Target::Diff { anchor, scope } = target else {
            return None;
        };

        Some(Self {
            file_path: anchor.lines.file_path,
            side: anchor.lines.side,
            scope,
            range: LineRange {
                start: anchor.lines.start_line,
                end: anchor.lines.end_line,
            },
        })
    }
}

/// Where lines land in another commit, and whether any of them changed there.
pub(crate) struct Landed {
    pub(crate) range: LineRange,
    pub(crate) changed: bool,
}

/// A thread that names a commit, as the follow step needs it.
pub(crate) struct AnchoredThread {
    id: ThreadId,
    pub(crate) commit_oid: CommitId,
    pub(crate) lines: Option<Lines>,
    pub(crate) code_changed: bool,
    pub(crate) written_on: Option<Original>,
}

/// The commit and lines a thread was written on, from its first follow.
pub(crate) struct Original {
    pub(crate) oid: CommitId,
    /// None on a thread about its commit as a whole.
    pub(crate) range: Option<LineRange>,
}

impl Original {
    /// A thread that never followed was written where it is.
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Self>> {
        let Some(StoredCommit(oid)) = row.get("from_oid")? else {
            return Ok(None);
        };

        let start: Option<u32> = row.get("from_start")?;
        let end: Option<u32> = row.get("from_end")?;

        Ok(Some(Self {
            oid,
            range: start.zip(end).map(|(start, end)| LineRange { start, end }),
        }))
    }
}

impl AnchoredThread {
    /// The move onto `to_oid`, where its lines landed. A thread on a commit as a
    /// whole has no lines to land.
    pub(crate) fn moved_to(self, to_oid: CommitId, landed: Option<Landed>) -> Move {
        Move {
            id: self.id,
            from_oid: self.commit_oid,
            from: self.lines.map(|lines| lines.range),
            to_oid,
            to: landed.as_ref().map(|landed| landed.range),
            code_changed: landed.is_some_and(|landed| landed.changed),
        }
    }
}

/// One thread's move, with the anchor it was read at, so a concurrent writer that
/// moved it first wins.
pub(crate) struct Move {
    id: ThreadId,
    from_oid: CommitId,
    from: Option<LineRange>,
    to_oid: CommitId,
    to: Option<LineRange>,
    code_changed: bool,
}

pub(super) fn on_commits(
    conn: &Connection,
    repo_path: &Path,
) -> Result<Vec<AnchoredThread>, TrunkError> {
    conn.all(
        "SELECT t.id, t.anchor_kind, t.commit_oid, t.file_path, t.source, t.side,
                    t.start_line, t.end_line, t.whole_file, t.code_changed,
                    f.from_oid, f.from_start, f.from_end
             FROM threads t
             LEFT JOIN thread_follows f ON f.rowid =
                 (SELECT rowid FROM thread_follows WHERE thread_id = t.id
                  ORDER BY rowid LIMIT 1)
             WHERE t.review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)
               AND t.anchor_kind IN ('diff', 'commit')
               AND t.commit_oid IS NOT NULL
               AND t.pin_block IS NULL",
        [repo_key(repo_path)],
        |row| {
            Ok(AnchoredThread {
                id: row.get("id")?,
                commit_oid: row.get("commit_oid").map(StoredCommit::id)?,
                lines: Lines::of(anchor::from_row(row)?),
                code_changed: row.get("code_changed")?,
                written_on: Original::read(row)?,
            })
        },
    )
}

/// Write each move whose thread still sits where it was read, and record it.
pub(super) fn apply(conn: &Connection, moves: &[Move], now: i64) -> Result<usize, TrunkError> {
    let mut applied = 0;
    for change in moves {
        if change.write(conn)? {
            change.record(conn, now)?;
            applied += 1;
        }
    }

    Ok(applied)
}

impl Move {
    /// Whether the thread was still where this move read it, and so moved.
    fn write(&self, conn: &Connection) -> Result<bool, TrunkError> {
        let stale = SnapshotStanding::NotASnapshot.is_stale(self.code_changed);
        let updated = conn.run(
            "UPDATE threads
                 SET commit_oid = ?2, start_line = ?3, end_line = ?4,
                     code_changed = ?5, stale = ?9
                 WHERE id = ?1 AND commit_oid = ?6
                   AND start_line IS ?7 AND end_line IS ?8",
            rusqlite::params![
                self.id,
                StoredCommit(self.to_oid),
                self.to.map(|range| range.start),
                self.to.map(|range| range.end),
                self.code_changed,
                StoredCommit(self.from_oid),
                self.from.map(|range| range.start),
                self.from.map(|range| range.end),
                stale,
            ],
        )?;

        Ok(updated > 0)
    }

    fn record(&self, conn: &Connection, now: i64) -> Result<(), TrunkError> {
        conn.run(
            "INSERT INTO thread_follows (thread_id, from_oid, to_oid, from_start, from_end,
                                         to_start, to_end, code_changed, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                self.id,
                StoredCommit(self.from_oid),
                StoredCommit(self.to_oid),
                self.from.map(|range| range.start),
                self.from.map(|range| range.end),
                self.to.map(|range| range.start),
                self.to.map(|range| range.end),
                self.code_changed,
                now,
            ],
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests;
