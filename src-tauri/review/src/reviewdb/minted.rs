//! Which oids Trunk minted as review snapshots.
//!
//! A snapshot is what Trunk minted, not what a commit claims to be: git lets
//! any commit carry the author a snapshot carries, so a fetched commit can look
//! exactly like one. The mint path records each snapshot here in the
//! transaction that stores its oid, and nothing else writes the record but the
//! v9 migration, which copied in the pointers the mint path had written before.
//! In particular `pins::reconcile` must not: it adopts any ref under the
//! keepalive namespace, and a mirror clone or a `+refs/*:refs/*` fetch can put
//! one there.

use super::repo_key;
use super::statements::Statements;
use super::stored_commit::StoredCommit;
use crate::snapshot::carries_snapshot_author;
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

/// What Trunk's own records say an anchor oid is.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Provenance {
    /// Trunk minted it as a snapshot.
    Minted,
    /// A thread or draft named it before the store kept a mint record, so only
    /// the commit's author can still say whether it was a snapshot.
    Legacy,
    /// Neither minted nor named before the mint record existed, so a real
    /// commit, whatever author it claims.
    Unrecorded,
}

/// Which of the store's two records name a commit.
struct Records {
    minted: bool,
    legacy: bool,
}

impl From<Records> for Provenance {
    fn from(records: Records) -> Self {
        match records {
            Records { minted: true, .. } => Self::Minted,
            Records { legacy: true, .. } => Self::Legacy,
            Records {
                minted: false,
                legacy: false,
            } => Self::Unrecorded,
        }
    }
}

impl Provenance {
    /// Whether `commit`, the commit this provenance was read for, is a review
    /// snapshot.
    #[must_use]
    pub fn names_a_snapshot(self, commit: &git2::Commit<'_>) -> bool {
        match self {
            Self::Minted => true,
            Self::Legacy => carries_snapshot_author(commit),
            Self::Unrecorded => false,
        }
    }
}

/// Record `oid` as a snapshot Trunk minted for this repo. Only the mint path
/// calls this.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn record(conn: &Connection, repo_path: &Path, oid: CommitId) -> Result<(), TrunkError> {
    conn.run(
        "INSERT OR IGNORE INTO minted_snapshots (repo_path, oid) VALUES (?1, ?2)",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid)],
    )?;

    Ok(())
}

/// What Trunk's records say `oid` is in this repo: minted as a snapshot, named
/// by a thread before mint records existed, or neither.
///
/// # Errors
///
/// Returns the `SQLite` error when a query fails.
pub fn provenance_of(
    conn: &Connection,
    repo_path: &Path,
    oid: CommitId,
) -> Result<Provenance, TrunkError> {
    let minted = was_minted(conn, repo_path, oid)?;
    let legacy: bool = conn.one(
        "SELECT EXISTS(SELECT 1 FROM legacy_snapshot_candidates \
             WHERE repo_path = ?1 AND oid = ?2)",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid)],
        |row| row.get(0),
    )?;

    Ok(Provenance::from(Records { minted, legacy }))
}

/// Every oid either record names in one repo, for a pass that asks about each of
/// its threads.
pub(crate) struct Snapshots {
    minted: HashSet<CommitId>,
    legacy: HashSet<CommitId>,
}

impl Snapshots {
    pub(crate) fn read(conn: &Connection, repo_path: &Path) -> Result<Self, TrunkError> {
        Ok(Self {
            minted: oids(
                conn,
                "SELECT oid FROM minted_snapshots WHERE repo_path = ?1",
                repo_path,
            )?,
            legacy: oids(
                conn,
                "SELECT oid FROM legacy_snapshot_candidates WHERE repo_path = ?1 AND oid <> ''",
                repo_path,
            )?,
        })
    }

    /// As [`provenance_of`], from what was read.
    pub(crate) fn provenance(&self, oid: CommitId) -> Provenance {
        Provenance::from(Records {
            minted: self.minted.contains(&oid),
            legacy: self.legacy.contains(&oid),
        })
    }
}

fn oids(conn: &Connection, sql: &str, repo_path: &Path) -> Result<HashSet<CommitId>, TrunkError> {
    let oids = conn.all(sql, [repo_key(repo_path)], |row| {
        row.get(0).map(StoredCommit::id)
    })?;

    Ok(oids.into_iter().collect())
}

/// Whether Trunk minted `oid` as a snapshot for this repo.
pub(crate) fn was_minted(
    conn: &Connection,
    repo_path: &Path,
    oid: CommitId,
) -> Result<bool, TrunkError> {
    conn.one(
        "SELECT EXISTS(SELECT 1 FROM minted_snapshots WHERE repo_path = ?1 AND oid = ?2)",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid)],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests;
