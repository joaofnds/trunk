use std::path::Path;

use rusqlite::Connection;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::super::ids::ThreadId;
use super::generation::Looked;
use crate::reviewdb::anchor;
use crate::reviewdb::minted::{Provenance, Snapshots};
use crate::reviewdb::repo_key;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::stored_commit::StoredCommit;
use crate::target::Target;

pub(super) struct Marked {
    pub(super) id: ThreadId,
    pub(super) target: Target,
    pub(super) provenance: Provenance,
    pub(super) was_stale: bool,
    pub(super) resolved_start_line: Option<u32>,
    pub(super) code_changed: bool,
}

/// The old state makes the write optimistic: a newer concurrent decision wins instead of
/// being silently replaced.
pub(super) struct Change {
    pub(super) id: ThreadId,
    pub(super) is_stale: bool,
    pub(super) resolved_start_line: Option<u32>,
    pub(super) was_stale: bool,
    pub(super) was_resolved_start_line: Option<u32>,
    pub(super) was_on: Option<CommitId>,
    pub(super) looked: Looked,
}

pub(super) fn read(connection: &Connection, repo_path: &Path) -> Result<Vec<Marked>, TrunkError> {
    let snapshots = Snapshots::read(connection, repo_path)?;

    connection.all(
        "SELECT id, anchor_kind, commit_oid, file_path, source, side, start_line,
                    end_line, pin_block, pin_ordinal, whole_file, stale,
                    resolved_start_line, code_changed
             FROM threads
             WHERE review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        [repo_key(repo_path)],
        |row| {
            let target = anchor::from_row(row)?;
            let provenance = target
                .commit()
                .map_or(Provenance::Unrecorded, |oid| snapshots.provenance(oid));

            Ok(Marked {
                id: row.get("id")?,
                target,
                provenance,
                was_stale: row.get("stale")?,
                resolved_start_line: row.get("resolved_start_line")?,
                code_changed: row.get("code_changed")?,
            })
        },
    )
}

pub(super) fn apply(connection: &Connection, changes: &[Change]) -> Result<usize, TrunkError> {
    let mut applied = 0;
    for change in changes {
        applied += connection.run(
            "UPDATE threads
                 SET stale = ?2, resolved_start_line = ?3
                 WHERE id = ?1 AND stale = ?4 AND resolved_start_line IS ?5
                   AND commit_oid IS ?6",
            rusqlite::params![
                change.id,
                change.is_stale,
                change.resolved_start_line,
                change.was_stale,
                change.was_resolved_start_line,
                change.was_on.map(StoredCommit),
            ],
        )?;
    }

    Ok(applied)
}
