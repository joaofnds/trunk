use std::collections::HashSet;
use std::path::{Path, PathBuf};

use git2::build::CheckoutBuilder;
use git2::{CheckoutNotificationType, Commit, Index, IndexEntry, Repository, StashApplyOptions};

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};

/// Apply a stash over whatever is staged and leave it staged, as `git stash apply` does.
///
/// libgit2 refuses any index that differs from HEAD, so the apply runs against HEAD's
/// entries in memory, and the staged entries go back once it has written the index.
/// The index on disk keeps the staged set until that write. The caller holds the
/// repository's write gate, from finding the stash's position to the last write.
pub(super) fn apply_keeping_staged(
    repo: &mut Repository,
    oid: CommitId,
    position: usize,
) -> Result<(), TrunkError> {
    let mut index = repo.index()?;
    let staged = unstage_in_memory(repo, &mut index, oid)?;
    apply_to_worktree(repo, position)?;

    for StagedChange { path, entry } in staged {
        match entry {
            Some(entry) => index.add(&entry)?,
            None => index.remove_path(&path)?,
        }
    }

    Ok(index.write()?)
}

/// One path the index stages over HEAD, with the entry to stage it again. `None` stages
/// a deletion.
struct StagedChange {
    path: PathBuf,
    entry: Option<IndexEntry>,
}

/// Point the in-memory index at HEAD's entries and return what it staged over them,
/// leaving the index file alone.
fn unstage_in_memory(
    repo: &Repository,
    index: &mut Index,
    oid: CommitId,
) -> Result<Vec<StagedChange>, TrunkError> {
    let head_tree = repo.head()?.peel_to_tree()?;
    if index.has_conflicts() {
        return Err(TrunkError::new(
            Code::UnresolvedConflicts,
            "Resolve the conflicts in progress before applying a stash.",
        ));
    }

    let staged = staged_changes(repo, index, &head_tree)?;
    if staged.is_empty() {
        return Ok(staged);
    }

    refuse_overlap(&staged, &stash_paths(repo, &repo.find_commit(oid.oid())?)?)?;
    index.read_tree(&head_tree)?;

    Ok(staged)
}

fn staged_changes(
    repo: &Repository,
    index: &Index,
    head_tree: &git2::Tree,
) -> Result<Vec<StagedChange>, git2::Error> {
    let diff = repo.diff_tree_to_index(Some(head_tree), Some(index), None)?;

    Ok(changed_paths(&diff)
        .map(|path| StagedChange {
            entry: index.get_path(&path, 0),
            path,
        })
        .collect())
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

/// Every path the stash would write: its worktree changes and its untracked files.
fn stash_paths(repo: &Repository, stash: &Commit) -> Result<HashSet<PathBuf>, git2::Error> {
    let base = stash.parent(0)?.tree()?;
    let tracked = repo.diff_tree_to_tree(Some(&base), Some(&stash.tree()?), None)?;
    let mut paths: HashSet<_> = changed_paths(&tracked).collect();
    if let Ok(untracked) = stash.parent(2) {
        let untracked = repo.diff_tree_to_tree(None, Some(&untracked.tree()?), None)?;
        paths.extend(changed_paths(&untracked));
    }

    Ok(paths)
}

fn changed_paths<'a>(diff: &'a git2::Diff<'_>) -> impl Iterator<Item = PathBuf> + 'a {
    diff.deltas()
        .filter_map(|delta| delta.new_file().path().map(Path::to_path_buf))
}

/// libgit2 applies a stash that conflicts and leaves the conflicts in the index. An apply
/// that fails with a checkout conflict wrote nothing, because a change in the worktree
/// stood where the stash would write.
fn apply_to_worktree(repo: &mut Repository, position: usize) -> Result<(), TrunkError> {
    let mut blocked = Vec::new();
    let applied = {
        let mut checkout = CheckoutBuilder::new();
        checkout
            .notify_on(CheckoutNotificationType::CONFLICT)
            .notify(|_, path, _, _, _| {
                blocked.extend(path.map(|path| path.display().to_string()));
                true
            });
        let mut options = StashApplyOptions::new();
        options.checkout_options(checkout);
        repo.stash_apply(position, Some(&mut options))
    };

    applied.map_err(|error| {
        if error.code() != git2::ErrorCode::Conflict {
            return error.into();
        }

        TrunkError::new(
            Code::StashOverwritesChanges,
            format!(
                "Applying this stash would overwrite your changes to {}. Commit, stash or discard them, then try again.",
                blocked.join(", ")
            ),
        )
    })
}
