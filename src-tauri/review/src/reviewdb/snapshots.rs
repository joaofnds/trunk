//! The snapshot commits a repository's working tree and index are pinned at, shared by
//! every review of it.
//!
//! Each new snapshot is compared with the one pinned here, and the same content keeps its
//! commit. The frontend finds a comment on uncommitted work by these oids.

use super::repo_key;
use super::statements::Statements;
use super::stored_commit::StoredCommit;
use crate::snapshot::SnapshotKind;
use rusqlite::{Connection, Row};
use serde::Serialize;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, Default, TS)]
#[ts(rename = "ReviewSnapshots")]
pub struct RepoSnapshots {
    pub working_tree_snapshot: Option<CommitId>,
    pub index_snapshot: Option<CommitId>,
}

impl RepoSnapshots {
    /// The stored oid for one kind, if the repo has one.
    #[must_use]
    pub const fn for_kind(&self, kind: SnapshotKind) -> Option<CommitId> {
        match kind {
            SnapshotKind::Workdir => self.working_tree_snapshot,
            SnapshotKind::Index => self.index_snapshot,
        }
    }

    /// Every snapshot oid this repo has pinned.
    #[must_use]
    pub(crate) fn oids(&self) -> Vec<CommitId> {
        [self.working_tree_snapshot, self.index_snapshot]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// The repo's pinned snapshots. A repo with none gets the empty pair.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn get(conn: &Connection, repo_path: &Path) -> Result<RepoSnapshots, TrunkError> {
    let snapshots = conn.first(
        "SELECT working_tree_snapshot, index_snapshot FROM repo_snapshots WHERE repo_path = ?1",
        [repo_key(repo_path)],
        |row| {
            Ok(RepoSnapshots {
                working_tree_snapshot: read(row, "working_tree_snapshot")?,
                index_snapshot: read(row, "index_snapshot")?,
            })
        },
    )?;

    Ok(snapshots.unwrap_or_default())
}

fn read(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<CommitId>> {
    let pinned: Option<StoredCommit> = row.get(column)?;

    Ok(pinned.map(StoredCommit::id))
}

/// Point one of the repo's snapshot fields at `oid`, leaving the other alone.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn set(
    conn: &Connection,
    repo_path: &Path,
    kind: SnapshotKind,
    oid: CommitId,
    now: i64,
) -> Result<(), TrunkError> {
    let column = match kind {
        SnapshotKind::Workdir => "working_tree_snapshot",
        SnapshotKind::Index => "index_snapshot",
    };

    conn.run(
        &format!(
            "INSERT INTO repo_snapshots (repo_path, {column}, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(repo_path) DO UPDATE SET
                 {column} = excluded.{column},
                 updated_at = excluded.updated_at"
        ),
        rusqlite::params![repo_key(repo_path), StoredCommit(oid), now],
    )?;

    Ok(())
}
