//! Marking a repository's threads from what a look at it says.

use super::checkout::SnapshotStanding;
use super::generation::{Clock, Looked};
use super::thread::{self, Change, Marked};
use crate::anchor::Anchor;
use crate::content_pin;
use crate::content_pin::ContentPin;
use crate::reviewdb::Store;
use crate::reviewdb::minted::Provenance;
use crate::target::{Scope, Target};
use std::path::Path;
use trunk_git::error::TrunkError;

/// `standing` receives each anchor oid with its `Provenance`, read in the same
/// store read as the threads, so the callback never needs the store: calling
/// back into it from there would deadlock on the store's mutex.
pub(super) fn over_everything(
    store: &Store,
    repo_path: &Path,
    standing: &impl Fn(&str, Provenance) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Result<Option<String>, TrunkError>,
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

/// `standing` answers `None` for an anchor the refs alone cannot place, which keeps its
/// marker. The write is quiet, since the view that asked reads the result itself.
pub(super) fn over_the_refs(
    store: &Store,
    repo_path: &Path,
    standing: &impl Fn(&str, Provenance) -> Result<Option<SnapshotStanding>, TrunkError>,
) -> Result<usize, TrunkError> {
    let clock = Clock::of(store, repo_path);
    let pass = clock.start_refs();
    let threads = store.read(|conn| thread::read(conn, repo_path))?;
    let changes = plan_from_refs(threads, standing)?;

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
///
/// A pinned file that will not read decides nothing, so its thread keeps its marker.
fn plan(
    threads: Vec<Marked>,
    standing: &impl Fn(&str, Provenance) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Result<Option<String>, TrunkError>,
) -> Result<Vec<Change>, TrunkError> {
    let mut changes = Vec::new();
    for thread in threads {
        let verdict = match &thread.target {
            Target::CurrentFile { pin, scope } => {
                let Ok(text) = read_file(&pin.file_path) else {
                    continue;
                };
                Verdict::on_pin(pin, *scope, text)
            }
            Target::Diff {
                anchor: Anchor {
                    commit_oid: oid, ..
                },
                ..
            }
            | Target::Commit(oid) => {
                let standing = standing(oid, thread.provenance)?;
                Verdict::on_anchor(standing, thread.provenance, thread.code_changed)
            }
            Target::None => Verdict::FRESH,
        };
        changes.extend(verdict.change(thread));
    }

    Ok(changes)
}

fn plan_from_refs(
    threads: Vec<Marked>,
    standing: &impl Fn(&str, Provenance) -> Result<Option<SnapshotStanding>, TrunkError>,
) -> Result<Vec<Change>, TrunkError> {
    let mut changes = Vec::new();
    for thread in threads {
        let Some(oid) = thread.target.commit() else {
            continue;
        };
        let Some(standing) = standing(oid, thread.provenance)? else {
            continue;
        };

        let verdict = Verdict::on_anchor(standing, thread.provenance, thread.code_changed);
        if verdict.looked == Looked::AtTheRefs {
            changes.extend(verdict.change(thread));
        }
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
    fn on_pin(pin: &ContentPin, scope: Scope, text: Option<String>) -> Self {
        let Some(text) = text else {
            return Self {
                stale: true,
                ..Self::FRESH
            };
        };

        if scope == Scope::WholeFile {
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
