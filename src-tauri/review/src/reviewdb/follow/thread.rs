//! Moving one thread to the commit that replaced its own.

use super::super::ids::ThreadId;
use super::lines::{self, LineRange, Lines};
use crate::reviewdb::anchor;
use crate::reviewdb::repo_key;
use crate::reviewdb::stale::SnapshotStanding;
use crate::reviewdb::statements::Statements;
use git2::{Commit, Oid, Repository};
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit;
use trunk_git::error::TrunkError;

/// A thread that names a commit, as the follow step needs it.
pub(super) struct AnchoredThread {
    id: ThreadId,
    pub(super) commit_oid: String,
    lines: Option<Lines>,
    code_changed: bool,
    written_on: Option<Original>,
}

/// The commit and lines a thread was written on, from its first follow.
struct Original {
    oid: String,
    /// None on a thread about its commit as a whole.
    range: Option<LineRange>,
}

impl Original {
    /// A thread that never followed was written where it is.
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Self>> {
        let Some(oid) = row.get("from_oid")? else {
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

/// One thread's move, with the anchor it was read at, so a concurrent writer that
/// moved it first wins.
pub(super) struct Move {
    id: ThreadId,
    from_oid: String,
    from: Option<LineRange>,
    to_oid: String,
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
                commit_oid: row.get("commit_oid")?,
                lines: Lines::of(anchor::from_row(row)?),
                code_changed: row.get("code_changed")?,
                written_on: Original::read(row)?,
            })
        },
    )
}

/// The move that takes `thread` from `left` to `replacement`, deciding whether
/// its code changed against the commit it was written on.
pub(super) fn carry(
    repo: &Repository,
    left: &Commit<'_>,
    replacement: &Commit<'_>,
    thread: AnchoredThread,
) -> Result<Move, TrunkError> {
    let to_oid = replacement.id().to_string();
    let Some(lines) = &thread.lines else {
        return Ok(Move {
            id: thread.id,
            from_oid: thread.commit_oid,
            from: None,
            to_oid,
            to: None,
            code_changed: false,
        });
    };

    let basis = Basis::of(repo, left, &thread, lines.range)?;
    let written = Lines {
        range: basis.range,
        ..lines.clone()
    };
    let landed = lines::carry(repo, &basis.commit, replacement, &written)?;

    Ok(Move {
        from: Some(lines.range),
        id: thread.id,
        from_oid: thread.commit_oid,
        to_oid,
        to: Some(landed.range),
        code_changed: landed.changed || basis.changed_before,
    })
}

/// What a thread's code is compared against, where its lines are numbered.
struct Basis<'r> {
    commit: Commit<'r>,
    range: LineRange,
    changed_before: bool,
}

impl<'r> Basis<'r> {
    /// The commit the thread was written on. Where that one was collected, the
    /// commit it sits on now, keeping any change found before.
    fn of(
        repo: &'r Repository,
        left: &Commit<'r>,
        thread: &AnchoredThread,
        range: LineRange,
    ) -> Result<Self, TrunkError> {
        let Some(written_on) = &thread.written_on else {
            return Ok(Self {
                commit: left.clone(),
                range,
                changed_before: false,
            });
        };

        let original = commit::find(repo, Oid::from_str(&written_on.oid)?)?;

        Ok(original.map_or_else(
            || Self {
                commit: left.clone(),
                range,
                changed_before: thread.code_changed,
            },
            |commit| Self {
                commit,
                range: written_on.range.unwrap_or(range),
                changed_before: false,
            },
        ))
    }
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
                self.to_oid,
                self.to.map(|range| range.start),
                self.to.map(|range| range.end),
                self.code_changed,
                self.from_oid,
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
                self.from_oid,
                self.to_oid,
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
