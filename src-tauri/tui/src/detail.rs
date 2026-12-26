use git2::{Diff, Repository};
use trunk_git::commit::Commit;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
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
    pub path: GitPath,
    pub old_path: Option<GitPath>,
    pub change: Change,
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
            path: file.path,
            old_path: file.old_path,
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
