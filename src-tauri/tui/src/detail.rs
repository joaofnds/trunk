use git2::{Diff, Repository};
use trunk_git::commit::Commit;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::TrunkError;
use trunk_git::status::{ChangedFile, WorkingTree, changed_files, working_tree};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Wip,
    Commit(CommitId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Uncommitted(WorkingTree),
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
            Self::Uncommitted(tree) => groups(tree)
                .into_iter()
                .flat_map(|(group, files)| {
                    files.iter().map(move |file| Listed {
                        changeset: Changeset::Uncommitted(group),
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
    Uncommitted(Group),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'d> {
    pub changeset: Changeset,
    pub file: &'d ChangedFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Conflicted,
    Unstaged,
    Staged,
}

/// The files of `tree` in the order the detail pane lists them.
pub(crate) fn groups(tree: &WorkingTree) -> [(Group, &[ChangedFile]); 3] {
    [
        (Group::Conflicted, &tree.conflicted),
        (Group::Unstaged, &tree.unstaged),
        (Group::Staged, &tree.staged),
    ]
}

/// # Errors
///
/// Returns the git error when the hash does not parse or [`commit`] or [`working_tree`]
/// fails.
pub(crate) fn read(repo: &Repository, selection: &Selection) -> Result<Detail, TrunkError> {
    match selection {
        Selection::Wip => Ok(Detail::Uncommitted(working_tree(repo)?)),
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

/// # Errors
///
/// Returns the git error when the commit, its trees or its diff will not read.
pub(crate) fn commit(repo: &Repository, oid: CommitId) -> Result<(Commit, Changes), TrunkError> {
    let commit = repo.find_commit(oid.oid())?;
    let diff = commit_diff(repo, &commit, &DiffRequestOptions::default())?;

    Ok((Commit::of(&commit), changes(&diff)?))
}

fn changes(diff: &Diff<'_>) -> Result<Changes, git2::Error> {
    let totals = diff.stats()?;

    Ok(Changes {
        files: changed_files(diff),
        insertions: totals.insertions(),
        deletions: totals.deletions(),
    })
}

#[cfg(test)]
mod tests;
