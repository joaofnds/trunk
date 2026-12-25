mod entries;

pub use entries::Entries;

use git2::{Delta, Diff, DiffDelta, Repository, Status, StatusOptions, StatusShow};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::diff::{DiffRequestOptions, staged_diff};
use crate::error::TrunkError;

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

/// A change to a file git tracks, a conflicted one left out.
const TRACKED_CHANGE_BITS: Status = STAGED_BITS.union(UNSTAGED_BITS.difference(Status::WT_NEW));

pub(crate) const DIRTY_BITS: Status = STAGED_BITS.union(UNSTAGED_BITS).union(Status::CONFLICTED);

/// Whether the working tree or the index holds a change, an untracked file included.
///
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

/// What became of a file between one side of the repository and the next.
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
    /// What `delta` says became of its file, or `None` where the file is as it was or
    /// cannot be read.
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

/// A file one side of the repository holds changed, by the path git holds it under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: Vec<u8>,
    /// Where a renamed file came from.
    pub old_path: Option<Vec<u8>>,
    pub change: Change,
}

impl ChangedFile {
    /// The file `delta` names, which for a rename is the path it moved to, or `None` where
    /// the file is as it was or cannot be read.
    #[must_use]
    pub fn of(delta: &DiffDelta<'_>) -> Option<Self> {
        let change = Change::of(delta.status())?;
        let old = delta.old_file().path_bytes();
        let path = delta.new_file().path_bytes().or(old)?;

        Some(Self {
            path: path.to_vec(),
            old_path: old.filter(|old| *old != path).map(<[u8]>::to_vec),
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

/// Every changed file, on the side it changed on: the index against HEAD is staged, the
/// working tree against the index is unstaged, and a conflicted file is on neither.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkingTree {
    pub staged: Vec<ChangedFile>,
    pub unstaged: Vec<ChangedFile>,
    pub conflicted: Vec<ChangedFile>,
}

/// The working tree's changed files, each staged rename paired into one.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn working_tree(repo: &Repository) -> Result<WorkingTree, TrunkError> {
    let mut staged = changed_files(&staged_diff(repo, &DiffRequestOptions::default())?);
    staged.retain(|file| file.change != Change::Conflicted);

    let entries = Entries::read(repo, dirty_status_options().show(StatusShow::Workdir))?;
    let (conflicted, unstaged) = entries
        .iter()
        .filter_map(|entry| ChangedFile::of(&entry.unstaged()?))
        .partition(|file| file.change == Change::Conflicted);

    Ok(WorkingTree {
        staged,
        unstaged,
        conflicted,
    })
}

#[cfg(test)]
mod tests;
