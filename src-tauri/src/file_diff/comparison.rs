use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::diff::renames::{Sides, paired_diff};
use trunk_git::error::TrunkError;

use super::FileDiff;
use super::delta::{DiffSource, diff_one_file, file_metadata_list};
use crate::diff_stat::DiffStat;

/// Two commits set side by side. Neither has to be an ancestor of the other.
#[derive(Debug, Clone, Copy)]
pub struct Comparison {
    /// The commit compared from, or `None` for a tree with no files, which is what
    /// stands before a root commit.
    pub base: Option<CommitId>,
    pub target: CommitId,
}

impl Comparison {
    /// The files that differ: each one's path, status and whether it is binary, with no
    /// hunks.
    ///
    /// # Errors
    ///
    /// Returns the git error when either commit is missing or the diff will not build.
    pub fn files(self, repo: &git2::Repository) -> Result<Vec<FileDiff>, TrunkError> {
        let diff = self.diff(repo, &DiffRequestOptions::default())?;

        Ok(file_metadata_list(&diff))
    }

    /// One file's diff between the two commits.
    ///
    /// # Errors
    ///
    /// Returns the git error when either commit is missing or the diff will not build.
    pub fn file(
        self,
        repo: &git2::Repository,
        file_path: impl AsRef<[u8]>,
        options: &DiffRequestOptions,
    ) -> Result<Vec<FileDiff>, TrunkError> {
        let diff = self.diff(repo, options)?;

        diff_one_file(&diff, repo, file_path.as_ref(), DiffSource::Commit)
    }

    /// How much changes between the two commits.
    ///
    /// # Errors
    ///
    /// Returns the git error when either commit is missing or the diff will not build.
    pub fn stat(self, repo: &git2::Repository) -> Result<DiffStat, TrunkError> {
        DiffStat::of(&self.diff(repo, &DiffRequestOptions::default())?)
    }

    fn diff<'repo>(
        self,
        repo: &'repo git2::Repository,
        options: &DiffRequestOptions,
    ) -> Result<git2::Diff<'repo>, TrunkError> {
        let base = self.base.map(|oid| tree_of(repo, oid)).transpose()?;
        let target = tree_of(repo, self.target)?;

        paired_diff(
            repo,
            Sides::Trees {
                old: base.as_ref(),
                new: Some(&target),
            },
            options,
        )
    }
}

fn tree_of(repo: &git2::Repository, oid: CommitId) -> Result<git2::Tree<'_>, git2::Error> {
    repo.find_commit(oid.oid())?.tree()
}
