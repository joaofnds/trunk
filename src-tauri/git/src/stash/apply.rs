use std::collections::HashSet;
use std::path::PathBuf;

use git2::build::CheckoutBuilder;
use git2::{CheckoutNotificationType, Diff, Index, IndexEntry, Repository, Tree};

use super::stashed_work::{Restored, StashedWork};
use super::{is_listed, no_longer_listed, paths_of, would_overwrite};
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::staging::restore_staged_paths;
use crate::status::changed_files;

/// Apply a stash over whatever is staged and leave it staged, as `git stash apply` does.
///
/// The stash is merged with HEAD, not with what is staged, so HEAD's entries stand in for
/// the staged ones in memory, and the staged ones go back once the files are written.
/// The index on disk keeps the staged set until that write. The caller holds the
/// repository's write gate.
pub(super) fn apply_keeping_staged(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    if !is_listed(repo, oid)? {
        return Err(no_longer_listed());
    }

    let work = StashedWork::of(repo, oid)?;
    let head = repo.head()?.peel_to_tree()?;
    let mut index = repo.index()?;
    let staged = unstage_in_memory(repo, &mut index, &head, &work)?;
    restore(repo, &mut index, work.merged_into(repo, &head)?)?;

    for StagedChange { path, entry } in staged {
        match entry {
            Some(entry) => index.add(&entry)?,
            None => index.remove_path(&path)?,
        }
    }

    Ok(index.write()?)
}

/// Writes every file in one checkout, so a file in the way of any of them leaves all of them
/// as they were. A file the stash changed is left unstaged, and one it added is staged.
fn restore(repo: &Repository, index: &mut Index, mut work: Restored) -> Result<(), TrunkError> {
    let conflicted = work.files.has_conflicts();
    let mut blocked = Vec::new();
    let mut checkout = CheckoutBuilder::new();
    checkout
        .safe()
        .refresh(false)
        .overwrite_ignored(false)
        .update_index(conflicted)
        .our_label("Updated upstream")
        .their_label("Stashed changes")
        .notify_on(CheckoutNotificationType::CONFLICT)
        .notify(|_, path, _, _, _| {
            blocked.extend(path.map(|path| path.display().to_string()));
            true
        });
    let written = repo.checkout_index(Some(&mut work.files), Some(&mut checkout));
    drop(checkout);

    written.map_err(|error| {
        if error.code() == git2::ErrorCode::Conflict {
            would_overwrite(&blocked)
        } else {
            error.into()
        }
    })?;

    if conflicted {
        for path in &work.untracked {
            index.remove_path(path)?;
        }
    } else {
        for entry in work
            .added
            .iter()
            .filter_map(|path| work.files.get_path(path, 0))
        {
            index.add(&entry)?;
        }
    }

    Ok(())
}

/// One path the index stages over HEAD, with the entry to stage it again. `None` stages
/// a deletion.
struct StagedChange {
    path: PathBuf,
    entry: Option<IndexEntry>,
}

fn unstage_in_memory(
    repo: &Repository,
    index: &mut Index,
    head: &Tree<'_>,
    work: &StashedWork<'_>,
) -> Result<Vec<StagedChange>, TrunkError> {
    if index.has_conflicts() {
        return Err(TrunkError::new(
            Code::UnresolvedConflicts,
            "Resolve the conflicts in progress before applying a stash.",
        ));
    }

    let diff = repo.diff_tree_to_index(Some(head), Some(index), None)?;
    let staged = staged_changes(index, &diff)?;
    if staged.is_empty() {
        return Ok(staged);
    }

    refuse_overlap(&staged, &work.paths(repo)?)?;
    let paths = staged.iter().map(|change| change.path.as_path()).collect();
    restore_staged_paths(index, &diff, &paths)?;

    Ok(staged)
}

fn staged_changes(index: &Index, diff: &Diff) -> Result<Vec<StagedChange>, TrunkError> {
    let staged = paths_of(&changed_files(diff))?
        .into_iter()
        .map(|path| StagedChange {
            entry: index.get_path(&path, 0),
            path,
        })
        .collect();

    Ok(staged)
}

/// Git would merge a staged path with the stash's change to it, and putting the staged
/// entry back over that path would hide the stash's change.
fn refuse_overlap(staged: &[StagedChange], written: &HashSet<PathBuf>) -> Result<(), TrunkError> {
    let overlap: Vec<String> = staged
        .iter()
        .filter(|change| written.contains(&change.path))
        .map(|change| change.path.display().to_string())
        .collect();
    if overlap.is_empty() {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::StashOverlapsStaged,
        format!(
            "This stash changes files you have staged: {}. Commit or unstage them, then try again.",
            overlap.join(", ")
        ),
    ))
}
