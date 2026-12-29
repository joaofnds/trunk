use std::collections::HashMap;
use std::path::Path;

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::checkout::SnapshotStanding;
use super::generation::{Clock, Looked};
use super::thread::{self, Change, Marked};
use crate::anchor::Anchor;
use crate::content_pin::ContentPin;
use crate::reviewdb::Store;
use crate::reviewdb::minted::Provenance;
use crate::target::{Scope, Target};

/// `standing` must not touch the store: it is called from inside a store read, and
/// calling back would deadlock on the store's mutex.
pub(super) fn over_everything(
    store: &Store,
    repo_path: &Path,
    standing: &impl Fn(CommitId, Provenance, Option<&str>) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Result<Option<String>, TrunkError>,
) -> Result<usize, TrunkError> {
    let clock = Clock::of(store, repo_path);
    let pass = clock.start_full();
    let threads = store.read(|connection| thread::read(connection, repo_path))?;
    let mut changes = plan(threads, standing, read_file)?;

    let newest = clock.hold();
    changes.retain(|change| newest.is_still(pass, change.looked));
    if changes.is_empty() {
        return Ok(0);
    }

    let result = store.write_if(
        |transaction| thread::apply(transaction, &changes),
        |changed| *changed > 0,
    );
    drop(newest);

    result
}

/// `standing` answers `None` for an anchor the refs alone cannot place, which keeps its
/// marker. The write is quiet, since the view that asked reads the result itself.
pub(super) fn over_the_refs(
    store: &Store,
    repo_path: &Path,
    standing: &impl Fn(CommitId, Provenance) -> Result<Option<SnapshotStanding>, TrunkError>,
) -> Result<usize, TrunkError> {
    let clock = Clock::of(store, repo_path);
    let pass = clock.start_refs();
    let threads = store.read(|connection| thread::read(connection, repo_path))?;
    let changes = plan_from_refs(threads, standing)?;

    let newest = clock.hold();
    if changes.is_empty() || !newest.is_still(pass, Looked::AtTheRefs) {
        return Ok(0);
    }

    let result = store.write_quiet(|transaction| thread::apply(transaction, &changes));
    drop(newest);

    result
}

/// Runs outside the store's mutex and any transaction, because observing the repository
/// can traverse the whole worktree and unrelated review writes would wait for it.
///
/// A pinned file that will not read decides nothing, so its thread keeps its marker.
fn plan(
    threads: Vec<Marked>,
    standing: &impl Fn(CommitId, Provenance, Option<&str>) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Result<Option<String>, TrunkError>,
) -> Result<Vec<Change>, TrunkError> {
    let mut looked_at = HashMap::new();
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
                let anchor = thread.target.anchor();
                let place = (*oid, anchor.map(|anchor| anchor.lines.file_path.clone()));
                let standing = match looked_at.get(&place) {
                    Some(standing) => *standing,
                    None => standing(*oid, thread.provenance, place.1.as_deref())?,
                };
                looked_at.insert(place, standing);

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
    standing: &impl Fn(CommitId, Provenance) -> Result<Option<SnapshotStanding>, TrunkError>,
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

struct Verdict {
    stale: bool,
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

        let line = pin.line_in(&text);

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

        Self {
            stale: standing.is_stale(code_changed),
            line: None,
            looked,
        }
    }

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
            was_on: thread.target.commit(),
            looked: self.looked,
        })
    }
}

#[cfg(test)]
mod tests;
