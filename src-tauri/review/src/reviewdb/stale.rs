//! Whether a thread still describes the code it was written against.
//!
//! Four rules. A snapshot-anchored thread is stale once the repo has moved
//! past the snapshot it names. A thread anchored to an oid the repository no
//! longer holds is stale whatever that oid was, because the code it describes
//! is unrecoverable and the excerpt is the only surviving copy. A thread that
//! followed its commit through a rewrite which changed its own lines is stale
//! while that holds (`follow`). A current-file
//! thread is stale once its pinned block occurs nowhere in the file (for one
//! about the whole file, once the file differs from it by a byte), and fresh
//! again the moment the content returns, as it does on switching back to the
//! branch that holds it.
//!
//! Whether an oid is a snapshot is Trunk's own record: `minted_snapshots`, and
//! for an oid a thread or draft named before that record existed,
//! `legacy_snapshot_candidates`, where the commit's author decides unless the
//! mint record holds the oid too. Both are read here in the same read as the
//! threads, as each anchor's `Provenance`.
//!
//! Whether a snapshot is still current is read from the working tree and index as
//! they are now. `repo_snapshots` cannot answer it: it moves only when a comment is
//! submitted, so it names the very snapshot the thread anchors to, and no thread
//! would ever read as superseded.

mod checkout;
mod generation;
mod pass;
mod thread;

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
