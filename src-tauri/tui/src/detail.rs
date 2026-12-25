use std::ffi::OsStr;
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use git2::{Diff, Repository};
use trunk_git::commit::Commit;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::TrunkError;
use trunk_git::status::{self, Change, working_tree};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Wip,
    Commit(CommitId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Uncommitted(Uncommitted),
    Commit(Box<Commit>, Changes),
}

impl Detail {
    #[must_use]
    pub fn of_commit(commit: Commit, changes: Changes) -> Self {
        Self::Commit(Box::new(commit), changes)
    }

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changeset {
    Commit(CommitId),
    Conflicted,
    Unstaged,
    Staged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'d> {
    pub changeset: Changeset,
    pub file: &'d ChangedFile,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uncommitted {
    pub conflicted: Vec<ChangedFile>,
    pub unstaged: Vec<ChangedFile>,
    pub staged: Vec<ChangedFile>,
}

impl Uncommitted {
    #[must_use]
    pub fn groups(&self) -> [(Group, &[ChangedFile]); 3] {
        [
            (Group::Conflicted, &self.conflicted),
            (Group::Unstaged, &self.unstaged),
            (Group::Staged, &self.staged),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Conflicted,
    Unstaged,
    Staged,
}

impl Group {
    #[must_use]
    pub const fn changeset(self) -> Changeset {
        match self {
            Self::Conflicted => Changeset::Conflicted,
            Self::Unstaged => Changeset::Unstaged,
            Self::Staged => Changeset::Staged,
        }
    }
}

/// # Errors
///
/// Returns the git error when the hash does not parse or [`commit`] or [`uncommitted`]
/// fails.
pub(crate) fn read(repo: &Repository, selection: &Selection) -> Result<Detail, TrunkError> {
    match selection {
        Selection::Wip => Ok(Detail::Uncommitted(uncommitted(repo)?)),
        Selection::Commit(oid) => {
            let (commit, changes) = commit(repo, *oid)?;
            Ok(Detail::of_commit(commit, changes))
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub files: Vec<ChangedFile>,
    pub insertions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: RepoPath,
    pub old_path: Option<RepoPath>,
    pub change: Change,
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

impl fmt::Display for RepoPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&String::from_utf8_lossy(&self.0))
    }
}

/// # Errors
///
/// Returns the git error when the commit, its trees or its diff will not read.
pub(crate) fn commit(repo: &Repository, oid: CommitId) -> Result<(Commit, Changes), TrunkError> {
    let commit = repo.find_commit(oid.oid())?;
    let diff = commit_diff(repo, &commit, &DiffRequestOptions::default())?;

    Ok((Commit::of(&commit), changes(&diff)?))
}

/// # Errors
///
/// Returns the git error when HEAD, the index or the working tree will not read.
pub(crate) fn uncommitted(repo: &Repository) -> Result<Uncommitted, TrunkError> {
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
            change: file.change,
        }
    }
}

fn changes(diff: &Diff<'_>) -> Result<Changes, git2::Error> {
    let totals = diff.stats()?;

    Ok(Changes {
        files: status::changed_files(diff)
            .into_iter()
            .map(ChangedFile::from)
            .collect(),
        insertions: totals.insertions(),
        deletions: totals.deletions(),
    })
}

#[cfg(test)]
mod tests;
