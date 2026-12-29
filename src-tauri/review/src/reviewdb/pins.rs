//! A snapshot nothing anchors to is not proof of an abandoned one: a comment is submitted
//! as two separate calls, so one minted for a submit still in flight looks the same.
//!
//! So `mark_minted` clears `anchored` each time an oid is handed out, and `mark_anchored`
//! sets it with the thread. Only a snapshot that has been anchored since, and whose
//! threads are gone, may be swept.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::repo_key;
use super::statements::Statements;
use super::stored_commit::StoredCommit;

/// Reverting the working tree to an earlier state hands the same oid out again, and a
/// stale `anchored = 1` would let the sweep reclaim the pin of a submit in flight.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub(crate) fn mark_minted(
    connection: &Connection,
    repo_path: &Path,
    oid: CommitId,
    now: i64,
) -> Result<(), TrunkError> {
    connection.run(
        "INSERT INTO snapshot_pins (repo_path, oid, anchored, minted_at)
         VALUES (?1, ?2, 0, ?3)
         ON CONFLICT(repo_path, oid) DO UPDATE SET
             anchored = 0,
             minted_at = excluded.minted_at",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid), now],
    )?;

    Ok(())
}

/// An oid with no row is usually a real commit, which has no pin.
///
/// A *pinned* snapshot with no row means the sweep reclaimed it while this submit was in
/// flight, so it is recorded again and the caller pins the ref again, or the comment is
/// lost.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub(crate) fn mark_anchored(
    connection: &Connection,
    repo_path: &Path,
    oid: CommitId,
    now: i64,
) -> Result<Anchored, TrunkError> {
    let updated = connection.run(
        "UPDATE snapshot_pins SET anchored = 1 WHERE repo_path = ?1 AND oid = ?2",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid)],
    )?;
    if updated > 0 {
        return Ok(Anchored::Marked);
    }

    connection.run(
        "INSERT INTO snapshot_pins (repo_path, oid, anchored, minted_at)
         VALUES (?1, ?2, 1, ?3)",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid), now],
    )?;

    Ok(Anchored::Restored)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Anchored {
    Marked,
    /// Nothing here can tell an ordinary commit, which needs no pin, from a snapshot
    /// whose pin the sweep reclaimed while this submit was in flight. The caller re-pins
    /// the second case only, telling them apart by Trunk's mint record (`minted`).
    Restored,
}

/// Long enough to cover a submit that is still in flight. Generous on purpose, since the
/// cost of waiting is a ref file and the cost of being early is a lost comment.
pub(crate) const IN_FLIGHT_GRACE_SECS: i64 = 24 * 60 * 60;

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub(crate) fn reclaimable(
    connection: &Connection,
    repo_path: &Path,
    now: i64,
) -> Result<HashSet<CommitId>, TrunkError> {
    let oids = connection.all(
        "SELECT oid FROM snapshot_pins
             WHERE repo_path = ?1 AND (anchored = 1 OR minted_at < ?2)",
        rusqlite::params![repo_key(repo_path), now - IN_FLIGHT_GRACE_SECS],
        |row| row.get(0).map(StoredCommit::id),
    )?;

    Ok(oids.into_iter().collect())
}

/// A ref with no row is adopted with `now` as its mint time and never deleted, because an
/// unrecorded ref is not evidence of garbage.
///
/// A row with no ref describes a pin that is gone, so it is dropped.
///
/// # Errors
///
/// Returns the `SQLite` error when a query or a write fails.
pub(crate) fn reconcile(
    connection: &Connection,
    repo_path: &Path,
    on_disk: &[CommitId],
    now: i64,
) -> Result<(), TrunkError> {
    let key = repo_key(repo_path);
    let refs: HashSet<CommitId> = on_disk.iter().copied().collect();

    let recorded: HashSet<CommitId> = connection
        .all(
            "SELECT oid FROM snapshot_pins WHERE repo_path = ?1",
            [&key],
            |row| row.get(0).map(StoredCommit::id),
        )?
        .into_iter()
        .collect();

    for &oid in refs.difference(&recorded) {
        mark_minted(connection, repo_path, oid, now)?;
    }

    // Drop only rows for refs that were already gone when the walk ran and are
    // still not there. A row minted after the walk describes a ref that exists;
    // the walk simply predates it, and dropping it would make the record lie
    // about a pin an in-flight submit is holding.
    let mut vanished = Vec::new();
    for &oid in recorded.difference(&refs) {
        if !minted_since(connection, repo_path, oid, now)? {
            vanished.push(oid);
        }
    }
    forget(connection, repo_path, &vanished)?;

    Ok(())
}

fn minted_since(
    connection: &Connection,
    repo_path: &Path,
    oid: CommitId,
    since: i64,
) -> Result<bool, TrunkError> {
    let minted: Option<i64> = connection.first(
        "SELECT minted_at FROM snapshot_pins WHERE repo_path = ?1 AND oid = ?2",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid)],
        |row| row.get(0),
    )?;

    Ok(minted.is_some_and(|m| m >= since))
}

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
#[cfg(test)]
pub(crate) fn recorded(
    connection: &Connection,
    repo_path: &Path,
    oid: CommitId,
) -> Result<bool, TrunkError> {
    connection.one(
        "SELECT EXISTS(SELECT 1 FROM snapshot_pins WHERE repo_path = ?1 AND oid = ?2)",
        rusqlite::params![repo_key(repo_path), StoredCommit(oid)],
        |row| row.get(0),
    )
}

/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub(crate) fn forget(
    connection: &Connection,
    repo_path: &Path,
    oids: &[CommitId],
) -> Result<(), TrunkError> {
    let key = repo_key(repo_path);

    for &oid in oids {
        connection.run(
            "DELETE FROM snapshot_pins WHERE repo_path = ?1 AND oid = ?2",
            rusqlite::params![&key, StoredCommit(oid)],
        )?;
    }

    Ok(())
}
