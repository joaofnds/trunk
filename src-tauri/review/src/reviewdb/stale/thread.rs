//! Reading what decides a thread's staleness, and writing the verdict back.

use super::generation::Looked;
use crate::reviewdb::minted::Provenance;
use crate::reviewdb::repo_key;
use crate::reviewdb::statements::Statements;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::error::TrunkError;

/// A thread's staleness inputs: the content pin when it has one, and the anchor
/// oid otherwise.
pub(super) struct Marked {
    pub(super) id: String,
    pub(super) commit_oid: Option<String>,
    pub(super) provenance: Provenance,
    pub(super) pin: Option<PinRef>,
    pub(super) was_stale: bool,
    pub(super) resolved_start_line: Option<u32>,
    /// A follow left the thread's own code different from the code it was
    /// written on, so it is stale while its commit exists.
    pub(super) code_changed: bool,
}

/// What the block search needs from a row. Not the full `ContentPin`: the
/// display range plays no part in deciding staleness.
pub(super) struct PinRef {
    pub(super) file_path: String,
    pub(super) block: String,
    pub(super) ordinal: u32,
    pub(super) whole_file: bool,
}

/// A decision paired with the row state it was based on. The old state makes
/// the write optimistic: a newer concurrent decision wins instead of being
/// silently replaced.
pub(super) struct Change {
    pub(super) id: String,
    pub(super) is_stale: bool,
    pub(super) resolved_start_line: Option<u32>,
    pub(super) was_stale: bool,
    pub(super) was_resolved_start_line: Option<u32>,
    pub(super) looked: Looked,
}

pub(super) fn read(conn: &Connection, repo_path: &Path) -> Result<Vec<Marked>, TrunkError> {
    conn.all(
        "SELECT id, commit_oid, stale, file_path, pin_block, pin_ordinal,
                    resolved_start_line,
                    EXISTS(SELECT 1 FROM minted_snapshots
                           WHERE repo_path = ?1 AND oid = threads.commit_oid) AS minted,
                    EXISTS(SELECT 1 FROM legacy_snapshot_candidates
                           WHERE repo_path = ?1 AND oid = threads.commit_oid) AS legacy,
                    whole_file, code_changed
             FROM threads
             WHERE review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        [repo_key(repo_path)],
        |row| {
            let file_path: Option<String> = row.get("file_path")?;
            let block: Option<String> = row.get("pin_block")?;
            let ordinal: Option<u32> = row.get("pin_ordinal")?;
            let whole_file: bool = row.get("whole_file")?;

            Ok(Marked {
                id: row.get("id")?,
                commit_oid: row.get("commit_oid")?,
                provenance: Provenance::of(row.get("minted")?, row.get("legacy")?),
                pin: block.zip(file_path).map(|(block, file_path)| PinRef {
                    file_path,
                    block,
                    ordinal: ordinal.unwrap_or(0),
                    whole_file,
                }),
                was_stale: row.get("stale")?,
                resolved_start_line: row.get("resolved_start_line")?,
                code_changed: row.get("code_changed")?,
            })
        },
    )
}

/// Apply only observations whose row still has the state that was read. A
/// concurrent external writer may have changed or removed the row while this
/// pass inspected the repository; that newer state must not be overwritten.
pub(super) fn apply(conn: &Connection, changes: &[Change]) -> Result<usize, TrunkError> {
    let mut applied = 0;
    for change in changes {
        applied += conn.run(
            "UPDATE threads
                 SET stale = ?2, resolved_start_line = ?3
                 WHERE id = ?1 AND stale = ?4 AND resolved_start_line IS ?5",
            rusqlite::params![
                change.id,
                change.is_stale,
                change.resolved_start_line,
                change.was_stale,
                change.was_resolved_start_line,
            ],
        )?;
    }

    Ok(applied)
}
