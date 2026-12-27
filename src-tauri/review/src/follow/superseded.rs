use super::by_commit;
use super::lines::{self, Replaced, first_parent_tree};
use crate::reviewdb::Store;
use crate::reviewdb::follows::{self, Landed, Lines, References};
use crate::reviewdb::minted::Provenance;
use crate::snapshot::SnapshotKind;
use git2::{Commit, Oid, Repository, Tree};
use std::path::Path;
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::tree_entry;

/// A snapshot holds every file, so one taken after a single file changed would leave the
/// comments on all the others on a snapshot no view shows. A comment moves while the change
/// it is about reads the same, and stays where it was written otherwise.
///
/// Every older snapshot of the kind is looked at, never the last one alone, so a comment
/// that stayed moves once its change reads the same again, and so does one that a failed
/// pass or a second window left behind.
///
/// # Errors
///
/// Returns the git error when a snapshot the repository holds will not read, and the
/// `SQLite` error when the read or the write fails.
pub(crate) fn bring_threads(
    store: &Store,
    repo: &Repository,
    repo_path: &Path,
    kind: SnapshotKind,
    latest: CommitId,
) -> Result<(), TrunkError> {
    let named = store.read(|conn| References::read(conn, repo_path))?;
    let replacement = repo.find_commit(latest.oid())?;
    let mut moves = Vec::new();

    for (oid, threads) in by_commit(named.threads) {
        let is_older = oid != latest.oid();
        if !is_older || named.snapshots.provenance(oid.into()) != Provenance::Minted {
            continue;
        }

        let Some(original) = commit::find(repo, oid)? else {
            continue;
        };

        if SnapshotKind::of(&original) != Some(kind) {
            continue;
        }

        let snapshots = Replaced {
            original: &original,
            replacement: &replacement,
        };
        for thread in threads {
            let Some(lines) = &thread.lines else {
                continue;
            };

            if let Some(landed) = landing(repo, snapshots, lines)? {
                moves.push(thread.moved_to(latest, Some(landed)));
            }
        }
    }

    if moves.is_empty() {
        return Ok(());
    }

    store.write(|conn| follows::re_anchor(conn, &moves))
}

fn landing(
    repo: &Repository,
    snapshots: Replaced<'_, '_>,
    lines: &Lines,
) -> Result<Option<Landed>, TrunkError> {
    let path = Path::new(&lines.file_path);
    let before = FileChange::held_by(snapshots.original, path)?;
    let after = FileChange::held_by(snapshots.replacement, path)?;
    if before == after {
        return Ok(Some(Landed {
            span: lines.span,
            changed: false,
        }));
    }

    if after.is_committed() {
        return Ok(None);
    }

    let landed = lines::carry(repo, snapshots, lines)?;
    if landed.changed {
        return Ok(None);
    }

    let was_changed = lines::are_changed_by(repo, snapshots.original, lines, lines.span)?;
    let is_changed = lines::are_changed_by(repo, snapshots.replacement, lines, landed.span)?;

    Ok((is_changed || !was_changed).then_some(landed))
}

/// One file's uncommitted change, as a snapshot holds it.
#[derive(PartialEq, Eq)]
struct FileChange {
    base: Option<Oid>,
    captured: Option<Oid>,
}

impl FileChange {
    fn held_by(snapshot: &Commit<'_>, path: &Path) -> Result<Self, TrunkError> {
        Ok(Self {
            base: held_at(first_parent_tree(snapshot)?.as_ref(), path)?,
            captured: held_at(Some(&snapshot.tree()?), path)?,
        })
    }

    fn is_committed(&self) -> bool {
        self.base == self.captured
    }
}

fn held_at(tree: Option<&Tree<'_>>, path: &Path) -> Result<Option<Oid>, TrunkError> {
    let Some(tree) = tree else {
        return Ok(None);
    };

    Ok(tree_entry::at(tree, path)?.map(|entry| entry.id()))
}
