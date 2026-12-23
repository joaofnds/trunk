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
//! threads and handed to the caller as each anchor's `Provenance`.
//! Whether a snapshot is still current is deliberately not decided here,
//! because that is a question about the repository as it stands now, not about
//! anything the store recorded. The caller answers it, and passes in the
//! verdict.
//!
//! `repo_snapshots` cannot answer it: it moves only when a comment is submitted, so it names
//! the very snapshot the thread anchors to, and no thread would ever read as
//! superseded.

mod generation;
mod thread;

use super::Store;
use super::minted::Provenance;
use crate::content_pin;
use generation::{Clock, Looked};
use std::path::Path;
use thread::{Change, Marked, PinRef};
use trunk_git::error::TrunkError;

/// Where a thread's anchor oid stands against the repository right now.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SnapshotStanding {
    /// A snapshot capturing what the repo would capture now.
    Current,
    /// A snapshot of a state the repo has moved past.
    Superseded,
    /// An oid this repository holds no commit for. Collection is the cause in
    /// practice, but the check cannot tell that from an oid naming a tree, a
    /// blob, or an object this repo never held. Either way the code the thread
    /// was written against is unreachable, so this is the most stale a thread
    /// can be. A commit that is present and will not read is not this, and the
    /// caller fails the pass on it.
    Collected,
    /// A real commit, which never goes stale. Also where an oid that will not
    /// parse lands: a corrupt row is not a collected object, and reporting
    /// unrecoverable code for a malformed record would point the same dangerous
    /// way `Collected` exists to fix.
    NotASnapshot,
}

/// Recompute `stale` for every thread of `repo_path`, returning how many rows
/// changed value.
///
/// `standing` receives each anchor oid with its `Provenance`, read in the same
/// store read as the threads, so the callback never needs the store: calling
/// back into it from there would deadlock on the store's mutex.
///
/// The count is what lets the caller stay quiet: a pass that changed nothing
/// must not bump the store revision, or every unrelated `.git` write would
/// refetch every thread in the panel.
///
/// # Errors
///
/// Returns the `SQLite` error when a query or a write fails, or the repository
/// error returned by `standing`.
///
/// # Panics
///
/// Panics when the process-wide per-repository generation is poisoned.
pub fn recompute(
    store: &Store,
    repo_path: &Path,
    standing: &impl Fn(&str, Provenance) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Option<String>,
) -> Result<usize, TrunkError> {
    let clock = Clock::of(store, repo_path);
    let pass = clock.start_full();
    let threads = store.read(|conn| thread::read(conn, repo_path))?;
    let mut changes = plan(threads, standing, read_file)?;

    let newest = clock.hold();
    changes.retain(|change| newest.is_still(pass, change.looked));

    let result = store.write_if(|tx| thread::apply(tx, &changes), |changed| *changed > 0);
    drop(newest);

    result
}

/// Refresh only real-commit availability. `None` preserves a snapshot marker;
/// file pins are never observed, and a pass over the working tree already
/// running still writes what it finds.
///
/// # Errors
///
/// Returns the `SQLite` error when a query or a write fails, or the repository
/// error returned by `stale_anchor`.
///
/// # Panics
///
/// Panics when the process-wide per-repository generation is poisoned.
pub fn recompute_refs(
    store: &Store,
    repo_path: &Path,
    stale_anchor: &impl Fn(&str, Provenance) -> Result<Option<bool>, TrunkError>,
) -> Result<usize, TrunkError> {
    let clock = Clock::of(store, repo_path);
    let pass = clock.start_refs();
    let threads = store.read(|conn| thread::read(conn, repo_path))?;
    let mut changes = Vec::new();

    for thread in threads.into_iter().filter(|thread| thread.pin.is_none()) {
        let Some(oid) = thread.commit_oid.as_deref() else {
            continue;
        };

        let Some(is_stale) = stale_anchor(oid, thread.provenance)? else {
            continue;
        };

        let verdict = Verdict {
            stale: is_stale || thread.code_changed,
            line: thread.resolved_start_line,
            looked: Looked::AtTheRefs,
        };
        changes.extend(verdict.change(thread));
    }

    let newest = clock.hold();
    if !newest.is_still(pass, Looked::AtTheRefs) {
        return Ok(0);
    }

    let result = store.write_quiet(|tx| thread::apply(tx, &changes));
    drop(newest);

    result
}

/// Decide the required updates without holding the process-wide store mutex or
/// a SQLite transaction. Repository observation can traverse the whole
/// worktree, so keeping it outside both is what lets unrelated review writes
/// continue while a background refresh is running.
fn plan(
    threads: Vec<Marked>,
    standing: &impl Fn(&str, Provenance) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Option<String>,
) -> Result<Vec<Change>, TrunkError> {
    let mut changes = Vec::new();
    for thread in threads {
        let verdict = match (&thread.pin, thread.commit_oid.as_deref()) {
            (Some(pin), _) => Verdict::on_pin(pin, read_file),
            (None, Some(oid)) => {
                let standing = standing(oid, thread.provenance)?;
                Verdict::on_anchor(standing, thread.provenance, thread.code_changed)
            }
            (None, None) => Verdict::FRESH,
        };
        changes.extend(verdict.change(thread));
    }

    Ok(changes)
}

/// What a look at the repository says about one thread.
struct Verdict {
    stale: bool,
    /// Where a pinned block sits now.
    line: Option<u32>,
    looked: Looked,
}

impl Verdict {
    const FRESH: Self = Self {
        stale: false,
        line: None,
        looked: Looked::AtTheWorkingTree,
    };

    /// A pin about the whole file is stale after any edit, byte for byte, because
    /// it cannot say which edit it is about. It still hangs above the file's first
    /// line, which exists for as long as the file does.
    fn on_pin(pin: &PinRef, read_file: &impl Fn(&str) -> Option<String>) -> Self {
        let Some(text) = read_file(&pin.file_path) else {
            return Self {
                stale: true,
                ..Self::FRESH
            };
        };

        if pin.whole_file {
            return Self {
                stale: text != pin.block,
                line: Some(1),
                ..Self::FRESH
            };
        }

        let line = content_pin::find(&text, &pin.block, pin.ordinal);

        Self {
            stale: line.is_none(),
            line,
            ..Self::FRESH
        }
    }

    const fn on_anchor(
        standing: SnapshotStanding,
        provenance: Provenance,
        code_changed: bool,
    ) -> Self {
        let looked = match (standing, provenance) {
            (SnapshotStanding::NotASnapshot, _)
            | (SnapshotStanding::Collected, Provenance::Unrecorded) => Looked::AtTheRefs,
            _ => Looked::AtTheWorkingTree,
        };
        let anchor_is_stale = matches!(
            standing,
            SnapshotStanding::Superseded | SnapshotStanding::Collected
        );

        Self {
            stale: code_changed || anchor_is_stale,
            line: None,
            looked,
        }
    }

    /// The write that brings `thread` to this verdict, or none where it holds.
    fn change(self, thread: Marked) -> Option<Change> {
        if self.stale == thread.was_stale && self.line == thread.resolved_start_line {
            return None;
        }

        Some(Change {
            id: thread.id,
            is_stale: self.stale,
            resolved_start_line: self.line,
            was_stale: thread.was_stale,
            was_resolved_start_line: thread.resolved_start_line,
            looked: self.looked,
        })
    }
}

#[cfg(test)]
mod tests;
