//! A thread is stale once the repository has moved past the snapshot it names, holds no
//! commit for its oid, or rewrote its own lines (`follow`).
//!
//! One on a current file is stale once its pinned block occurs nowhere in the file, and
//! fresh again the moment the content returns.
//!
//! Whether a snapshot is still current is read from the working tree and the index.
//! `repo_snapshots` cannot answer it: it moves only when a comment is submitted, so it
//! names the very snapshot the thread anchors to, and no thread would ever read as
//! superseded.

mod checkout;
mod generation;
mod pass;
mod thread;

pub(super) use checkout::SnapshotStanding;

use super::Store;
use checkout::Checkout;
use std::path::Path;
use trunk_git::error::TrunkError;

/// Recompute `stale` for every thread of the repository at `repo_path`, its canonical
/// path, returning how many rows changed value.
///
/// The count is what lets the caller stay quiet: a pass that changed nothing
/// must not bump the store revision, or every unrelated `.git` write would
/// refetch every thread in the panel.
///
/// # Errors
///
/// Returns the git error when the repository will not open, an anchor object is
/// present and will not read, or its trees will not build, and the `SQLite` error
/// when a query or a write fails. A failed pass leaves every marker as it stands,
/// because a repack can fail a read of a live commit for one pass.
///
/// # Panics
///
/// Panics when the process-wide per-repository generation is poisoned.
pub fn recompute(store: &Store, repo_path: &Path) -> Result<usize, TrunkError> {
    let checkout = Checkout::open(repo_path)?;

    pass::over_everything(
        store,
        repo_path,
        &|oid, provenance| checkout.standing_of(oid, provenance),
        &|file_path| checkout.text_of(file_path),
    )
}

/// Refresh only what the refs decide, reading no working file.
///
/// A snapshot keeps its marker, and a pass over the working tree already running
/// still writes what it finds.
///
/// # Errors
///
/// As [`recompute`].
///
/// # Panics
///
/// Panics when the process-wide per-repository generation is poisoned.
pub fn recompute_refs(store: &Store, repo_path: &Path) -> Result<usize, TrunkError> {
    let checkout = Checkout::open(repo_path)?;

    pass::over_the_refs(store, repo_path, &|oid, provenance| {
        checkout.standing_at_the_refs(oid, provenance)
    })
}
