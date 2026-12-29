//! A pin is a ref in the repository and a row in the store, so each function here changes
//! both inside one store transaction.
//!
//! A pin half made or half reclaimed would read as garbage while a composer holds its
//! snapshot.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use crate::follow;
use crate::reviewdb::{Store, minted, pins, snapshots, threads};
use crate::snapshot::{self, SnapshotKind};

/// Never unpins the snapshot it supersedes, which a comment still being submitted may be
/// about to land on. [`sweep`] reclaims that.
///
/// The files are read before the store is held, since every other review would wait while
/// large ones are. A snapshot another window pinned meanwhile may be of newer files, so
/// the files are then read again.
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
) -> Result<CommitId, TrunkError> {
    loop {
        let repo = git2::Repository::open(repo_path)?;
        let prior = store.read(|connection| latest(connection, repo_path, kind))?;
        let oid = snapshot::current(&repo, kind, prior.map(CommitId::oid))?;

        let pinned = store.write_if(
            |connection| {
                if latest(connection, repo_path, kind)? != prior {
                    return Ok(None);
                }

                snapshot::keep_snapshot_ref(&repo, oid)?;

                let oid = CommitId::from(oid);
                snapshots::set(connection, repo_path, kind, oid, now)?;
                pins::mark_minted(connection, repo_path, oid, now)?;
                // Here and never in `pins::mark_minted`, which `pins::reconcile` also
                // calls for any ref it finds in the keepalive namespace.
                minted::record(connection, repo_path, oid)?;

                Ok(Some(oid))
            },
            Option::is_some,
        )?;
        if let Some(oid) = pinned {
            bring_threads_or_report(store, &repo, repo_path, kind, oid);

            return Ok(oid);
        }
    }
}

/// A comment left behind is still in its review and the next comment tries it again, so a
/// failure never refuses the comment the snapshot is for.
fn bring_threads_or_report(
    store: &Store,
    repo: &git2::Repository,
    repo_path: &Path,
    kind: SnapshotKind,
    latest: CommitId,
) {
    if let Err(error) = follow::bring_threads(store, repo, repo_path, kind, latest) {
        eprintln!(
            "comments on older snapshots of {} stayed on them: {}",
            repo_path.display(),
            error.message
        );
    }
}

fn latest(
    connection: &Connection,
    repo_path: &Path,
    kind: SnapshotKind,
) -> Result<Option<CommitId>, TrunkError> {
    Ok(snapshots::get(connection, repo_path)?.for_kind(kind))
}

/// A snapshot no thread ever sat on may belong to a comment being submitted
/// (`docs/decisions/2026-08-31-snapshot-pin-sweep.md`).
///
/// A ref that will not delete keeps its row, so the next sweep tries it again.
///
/// # Errors
///
/// Returns the git error when the repository will not open or its pins will not
/// enumerate, and whatever the store returns when the write fails.
pub(crate) fn sweep(store: &Store, repo_path: &Path, now: i64) -> Result<usize, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;

    store.write_quiet(|connection| {
        let pinned: Vec<CommitId> = snapshot::pinned_snapshot_oids(&repo)?
            .into_iter()
            .map(CommitId::from)
            .collect();
        pins::reconcile(connection, repo_path, &pinned, now)?;

        let finished = finished_with(connection, repo_path, now)?;
        let mut reclaimed = 0;
        for oid in pinned {
            if !finished.contains(&oid) {
                continue;
            }

            if let Err(error) = snapshot::prune_snapshot_ref(&repo, oid.oid()) {
                eprintln!(
                    "pin {oid} in {} could not be unpinned: {}",
                    repo_path.display(),
                    error.message
                );
                continue;
            }

            pins::forget(connection, repo_path, &[oid])?;
            reclaimed += 1;
        }

        Ok(reclaimed)
    })
}

/// Runs after work that is already stored, so a sweep that fails is reported to stderr
/// and the next one tries again.
pub fn sweep_or_report(store: &Store, repo_path: &Path, now: i64) {
    if let Err(error) = sweep(store, repo_path, now) {
        eprintln!(
            "snapshot pin sweep failed for {}: {}",
            repo_path.display(),
            error.message
        );
    }
}

fn finished_with(
    connection: &Connection,
    repo_path: &Path,
    now: i64,
) -> Result<HashSet<CommitId>, TrunkError> {
    let mut finished = pins::reclaimable(connection, repo_path, now)?;
    let anchored = threads::anchored_oids(connection, repo_path)?;
    let current = snapshots::get(connection, repo_path)?.oids();
    finished.retain(|oid| !anchored.contains(oid) && !current.contains(oid));

    Ok(finished)
}
