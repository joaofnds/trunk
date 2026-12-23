//! Pinning the snapshots comments on uncommitted work sit on, and unpinning the ones no
//! comment needs any more.
//!
//! A pin is a ref in the repository and a row in the store, so each function here changes
//! both inside one store transaction. A pin half made or half reclaimed would read as
//! garbage while a composer holds its snapshot.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;
use trunk_git::error::TrunkError;

use crate::reviewdb::{Store, minted, pins, snapshots, threads};
use crate::snapshot::{self, SnapshotKind};

/// The snapshot of what the repository holds now for `kind`, pinned, minting one unless
/// the last one still matches.
///
/// It never unpins the snapshot it supersedes, which a comment still being submitted may
/// be about to land on. [`sweep`] reclaims that.
///
/// # Errors
///
/// Returns the git error when the repository will not open or the snapshot will not
/// build, and whatever the store returns when the write fails.
pub fn ensure(
    store: &Store,
    repo_path: &Path,
    kind: SnapshotKind,
    now: i64,
) -> Result<String, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;

    store.write(|conn| {
        let prior = snapshots::get(conn, repo_path)?
            .for_kind(kind)
            .map(git2::Oid::from_str)
            .transpose()?;
        let oid = snapshot::current(&repo, kind, prior)?;
        snapshot::keep_snapshot_ref(&repo, oid)?;

        let oid = oid.to_string();
        snapshots::set(conn, repo_path, kind, &oid, now)?;
        pins::mark_minted(conn, repo_path, &oid, now)?;
        // Here and never in `pins::mark_minted`, which `pins::reconcile` also calls for
        // any ref it finds in the keepalive namespace.
        minted::record(conn, repo_path, &oid)?;

        Ok(oid)
    })
}

/// Unpin the snapshots that are finished with, and return how many there were.
///
/// A pin goes only once a thread sat on its snapshot and none does now, or once it is too
/// old for any submit to still hold. A snapshot no thread ever sat on may belong to a
/// comment being submitted (`docs/decisions/2026-08-31-snapshot-pin-sweep.md`).
///
/// A ref that will not delete keeps its row, so the next sweep tries it again.
///
/// # Errors
///
/// Returns the git error when the repository will not open or its pins will not
/// enumerate, and whatever the store returns when the write fails.
pub fn sweep(store: &Store, repo_path: &Path, now: i64) -> Result<usize, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;

    store.write_quiet(|conn| {
        let pinned = snapshot::pinned_snapshot_oids(&repo)?;
        let on_disk: Vec<String> = pinned.iter().map(git2::Oid::to_string).collect();
        pins::reconcile(conn, repo_path, &on_disk, now)?;

        let finished = finished_with(conn, repo_path, now)?;
        let mut reclaimed = 0;
        for oid in pinned {
            let written = oid.to_string();
            if !finished.contains(&written) {
                continue;
            }

            if let Err(error) = snapshot::prune_snapshot_ref(&repo, oid) {
                eprintln!(
                    "pin {written} in {} could not be unpinned: {}",
                    repo_path.display(),
                    error.message
                );
                continue;
            }

            pins::forget(conn, repo_path, &[written])?;
            reclaimed += 1;
        }

        Ok(reclaimed)
    })
}

/// The snapshots no thread sits on, no composer can be holding and no view shows.
fn finished_with(
    conn: &Connection,
    repo_path: &Path,
    now: i64,
) -> Result<HashSet<String>, TrunkError> {
    let mut finished = pins::reclaimable(conn, repo_path, now)?;
    let anchored = threads::anchored_oids(conn, repo_path)?;
    let current = snapshots::get(conn, repo_path)?.oids();
    finished.retain(|oid| !anchored.contains(oid) && !current.contains(oid));

    Ok(finished)
}
