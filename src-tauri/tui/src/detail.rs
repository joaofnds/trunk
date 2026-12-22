//! What the detail pane shows for the selected row.
//!
//! It reads them as the GUI does (`get_commit_detail_inner`, `commit_diff` and `file_metadata_list` in
//! `src-tauri/src/commands/diff.rs`, and `src/lib/file-status.ts`, in the trunk repository
//! at 259699f).

use std::ffi::OsStr;
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use git2::{Delta, Diff, DiffDelta, Oid, Repository};
use trunk_git::commit::Commit;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::TrunkError;
use trunk_git::status::{self, Change, working_tree};

/// The graph row the pane describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Wip,
    /// A commit, by its full hash.
    Commit(String),
}

/// What the pane shows for a [`Selection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Uncommitted(Uncommitted),
    Commit(Box<Commit>, Changes),
}

impl Detail {
    /// The detail of `commit`, which made `changes`.
    #[must_use]
    pub fn of_commit(commit: Commit, changes: Changes) -> Self {
        Self::Commit(Box::new(commit), changes)
    }

    /// Every file the pane lists, in the order it lists them, each with the changes its
    /// diff shows.
    #[must_use]
    pub fn files(&self) -> Vec<Listed<'_>> {
        match self {
            Self::Commit(commit, changes) => changes
                .files
                .iter()
                .map(|file| Listed {
                    changeset: Changeset::Commit(commit.oid),
                    file,
                })
                .collect(),
            Self::Uncommitted(uncommitted) => uncommitted
                .groups()
                .into_iter()
                .flat_map(|(group, files)| {
                    files.iter().map(move |file| Listed {
                        changeset: group.changeset(),
                        file,
                    })
                })
                .collect(),
        }
    }
}

/// Which changes a file's diff shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changeset {
    /// A commit's, against its first parent.
    Commit(Oid),
    /// A conflicted file's, as the working tree holds it against HEAD, its conflict
    /// markers among them.
    Conflicted,
    /// The working tree's that the index does not hold.
    Unstaged,
    /// The index's that HEAD does not hold.
    Staged,
}

/// A file a detail lists, and the changes its diff shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'d> {
    pub changeset: Changeset,
    pub file: &'d ChangedFile,
}

/// The working tree's changes, each on the side it is on, as the GUI's staging panel
/// lists them. A file changed on both sides is on both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uncommitted {
    /// Files the index holds a conflict for, which are on neither side until resolved.
    pub conflicted: Vec<ChangedFile>,
    /// Changes the working tree holds that the index does not, untracked files among
    /// them.
    pub unstaged: Vec<ChangedFile>,
    /// Changes the index holds that HEAD does not.
    pub staged: Vec<ChangedFile>,
}

impl Uncommitted {
    /// Each group of files, in the order the pane lists them: a conflict first, then
    /// what is unstaged, then what is staged, as the GUI's staging panel orders them.
    #[must_use]
    pub fn groups(&self) -> [(Group, &[ChangedFile]); 3] {
        [
            (Group::Conflicted, &self.conflicted),
            (Group::Unstaged, &self.unstaged),
            (Group::Staged, &self.staged),
        ]
    }
}

/// Which of the uncommitted changes' lists a file is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Conflicted,
    Unstaged,
    Staged,
}

impl Group {
    /// The changes a diff of a file in this group shows.
    #[must_use]
    pub const fn changeset(self) -> Changeset {
        match self {
            Self::Conflicted => Changeset::Conflicted,
            Self::Unstaged => Changeset::Unstaged,
            Self::Staged => Changeset::Staged,
        }
    }
}

/// The detail of `selection`.
///
/// # Errors
///
/// Returns the git error when the hash does not parse or [`commit`] or [`uncommitted`]
/// fails.
pub fn read(repo: &Repository, selection: &Selection) -> Result<Detail, TrunkError> {
    match selection {
        Selection::Wip => Ok(Detail::Uncommitted(uncommitted(repo)?)),
        Selection::Commit(oid) => {
            let (commit, changes) = commit(repo, Oid::from_str(oid)?)?;
            Ok(Detail::of_commit(commit, changes))
        }
    }
}

/// The files a change touched and the lines it added and removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub files: Vec<ChangedFile>,
    pub insertions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: RepoPath,
    /// Where a renamed file's content came from.
    pub old_path: Option<RepoPath>,
    pub status: Status,
}

/// A path from the repository's root as git holds it, bytes that need not be UTF-8, so
/// git and the file system find the file a lossy name would miss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPath(Vec<u8>);

impl RepoPath {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    pub fn as_path(&self) -> &Path {
        Path::new(OsStr::from_bytes(&self.0))
    }
}

impl From<&[u8]> for RepoPath {
    fn from(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }
}

impl From<&str> for RepoPath {
    fn from(path: &str) -> Self {
        path.as_bytes().into()
    }
}

/// The path to read, with each byte sequence that is not UTF-8 drawn as U+FFFD.
impl fmt::Display for RepoPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&String::from_utf8_lossy(&self.0))
    }
}

/// A file's change in the GUI's file lists, which fold git's other kinds into these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

/// The commit `oid` and its changes against its first parent, or against nothing for a
/// root commit.
///
/// # Errors
///
/// Returns the git error when the commit, its trees or its diff will not read.
pub fn commit(repo: &Repository, oid: Oid) -> Result<(Commit, Changes), TrunkError> {
    let commit = repo.find_commit(oid)?;
    let diff = commit_diff(repo, &commit, &DiffRequestOptions::default())?;

    Ok((Commit::of(&commit), changes(&diff)?))
}

/// The working tree's changes, as trunk-git reads them for the GUI's staging list.
///
/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub fn uncommitted(repo: &Repository) -> Result<Uncommitted, TrunkError> {
    let tree = working_tree(repo)?;
    let listed =
        |files: Vec<status::ChangedFile>| files.into_iter().map(ChangedFile::from).collect();

    Ok(Uncommitted {
        conflicted: listed(tree.conflicted),
        unstaged: listed(tree.unstaged),
        staged: listed(tree.staged),
    })
}

impl From<status::ChangedFile> for ChangedFile {
    fn from(file: status::ChangedFile) -> Self {
        Self {
            path: RepoPath(file.path),
            old_path: file.old_path.map(RepoPath),
            status: match file.change {
                Change::New => Status::Added,
                Change::Modified => Status::Modified,
                Change::Deleted => Status::Deleted,
                Change::Renamed => Status::Renamed,
                Change::Typechange => Status::Typechange,
                Change::Conflicted => Status::Conflicted,
            },
        }
    }
}

/// The diff's files and the lines it added and removed.
fn changes(diff: &Diff<'_>) -> Result<Changes, git2::Error> {
    let totals = diff.stats()?;
    let mut files: Vec<_> = diff.deltas().map(|delta| changed_file(&delta)).collect();
    files.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));

    Ok(Changes {
        files,
        insertions: totals.insertions(),
        deletions: totals.deletions(),
    })
}

/// The file a diff's `delta` changed, in the one mapping every file list shares.
fn changed_file(delta: &DiffDelta<'_>) -> ChangedFile {
    let status = match delta.status() {
        Delta::Added | Delta::Untracked => Status::Added,
        Delta::Deleted => Status::Deleted,
        Delta::Renamed => Status::Renamed,
        Delta::Typechange => Status::Typechange,
        _ => Status::Modified,
    };
    let path = |file: git2::DiffFile<'_>| RepoPath::from(file.path_bytes().unwrap_or_default());

    ChangedFile {
        path: path(delta.new_file()),
        old_path: (status == Status::Renamed).then(|| path(delta.old_file())),
        status,
    }
}

#[cfg(test)]
mod tests;
