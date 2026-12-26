mod entries;

pub use entries::Entries;

use git2::{Delta, Diff, DiffDelta, Index, Repository, Status, StatusOptions, StatusShow};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::diff::{DiffRequestOptions, staged_diff};
use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::head;

/// The one definition of "dirty" in Trunk, shared by the graph walk and the status that
/// lists the changed files so the two cannot drift.
///
/// `include_ignored(false)` keeps ignored trees out of the scan, which libgit2's
/// defaults would otherwise walk on every refresh.
#[must_use]
pub fn dirty_status_options() -> StatusOptions {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .include_ignored(false)
        .recurse_untracked_dirs(true);
    opts
}

pub(crate) const STAGED_BITS: Status = Status::INDEX_NEW
    .union(Status::INDEX_MODIFIED)
    .union(Status::INDEX_DELETED)
    .union(Status::INDEX_RENAMED)
    .union(Status::INDEX_TYPECHANGE);

pub(crate) const UNSTAGED_BITS: Status = Status::WT_NEW
    .union(Status::WT_MODIFIED)
    .union(Status::WT_DELETED)
    .union(Status::WT_RENAMED)
    .union(Status::WT_TYPECHANGE);

const TRACKED_CHANGE_BITS: Status = STAGED_BITS.union(UNSTAGED_BITS.difference(Status::WT_NEW));

pub(crate) const DIRTY_BITS: Status = STAGED_BITS.union(UNSTAGED_BITS).union(Status::CONFLICTED);

/// # Errors
///
/// Returns the git error when the status walk fails.
pub fn has_changes(repo: &Repository) -> Result<bool, TrunkError> {
    if repo.is_bare() {
        return Ok(false);
    }

    let entries = Entries::read(repo, &mut dirty_status_options())?;

    Ok(entries
        .iter()
        .any(|entry| entry.status().intersects(DIRTY_BITS)))
}

/// `has_changes` for the graph, which is still worth drawing when the status will not read.
#[must_use]
pub fn worktree_dirty(repo: &Repository) -> bool {
    has_changes(repo).unwrap_or(false)
}

/// Whether a tracked file differs from HEAD or from the index. An untracked one does not
/// count, since git switches branches and pulls around it.
///
/// # Errors
///
/// Returns the git error when the status walk fails.
pub fn has_tracked_changes(repo: &Repository) -> Result<bool, TrunkError> {
    let mut opts = dirty_status_options();
    opts.include_untracked(false);
    let entries = Entries::read(repo, &mut opts)?;

    Ok(entries
        .iter()
        .any(|entry| entry.status().intersects(TRACKED_CHANGE_BITS)))
}

/// Whether `index` holds what HEAD does not, which on a branch with no commit is
/// everything it holds.
///
/// # Errors
///
/// Returns the git error when HEAD or the index will not read.
pub fn has_staged_changes(repo: &Repository, index: &Index) -> Result<bool, TrunkError> {
    let head = head::tree(repo)?;
    let staged = repo.diff_tree_to_index(head.as_ref(), Some(index), None)?;

    Ok(staged.deltas().len() > 0)
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
pub enum Change {
    New,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

impl Change {
    #[must_use]
    pub const fn of(delta: Delta) -> Option<Self> {
        match delta {
            Delta::Added | Delta::Untracked | Delta::Copied => Some(Self::New),
            Delta::Modified => Some(Self::Modified),
            Delta::Deleted => Some(Self::Deleted),
            Delta::Renamed => Some(Self::Renamed),
            Delta::Typechange => Some(Self::Typechange),
            Delta::Conflicted => Some(Self::Conflicted),
            Delta::Unmodified | Delta::Ignored | Delta::Unreadable => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: GitPath,
    pub old_path: Option<GitPath>,
    pub change: Change,
}

impl ChangedFile {
    #[must_use]
    pub fn of(delta: &DiffDelta<'_>) -> Option<Self> {
        let change = Change::of(delta.status())?;
        let old = delta.old_file().path_bytes();
        let path = delta.new_file().path_bytes().or(old)?;

        Some(Self {
            path: path.into(),
            old_path: old.filter(|old| *old != path).map(GitPath::from),
            change,
        })
    }
}

/// The files `diff` changes, sorted by path.
///
/// libgit2 holds a file that became a link as two, one removed and one added at the same
/// path, where git lists one file whose type changed.
#[must_use]
pub fn changed_files(diff: &Diff<'_>) -> Vec<ChangedFile> {
    let mut files: Vec<_> = diff
        .deltas()
        .filter_map(|delta| ChangedFile::of(&delta))
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|other, file| {
        let is_same_file = other.path == file.path;
        if is_same_file {
            file.change = Change::Typechange;
            file.old_path = file.old_path.take().or_else(|| other.old_path.take());
        }

        is_same_file
    });

    files
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkingTree {
    pub staged: Vec<ChangedFile>,
    pub unstaged: Vec<ChangedFile>,
    pub conflicted: Vec<ChangedFile>,
}

/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn working_tree(repo: &Repository) -> Result<WorkingTree, TrunkError> {
    let mut staged = changed_files(&staged_diff(repo, &DiffRequestOptions::default())?);
    staged.retain(|file| file.change != Change::Conflicted);

    let entries = Entries::read(repo, dirty_status_options().show(StatusShow::Workdir))?;
    let (conflicted, unstaged) = entries
        .unstaged()
        .into_iter()
        .partition(|file| file.change == Change::Conflicted);

    Ok(WorkingTree {
        staged,
        unstaged,
        conflicted,
    })
}

#[cfg(test)]
mod tests;
