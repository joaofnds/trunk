use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::diff::renames::{Sides, paired_diff};
use trunk_git::error::TrunkError;
use trunk_git::file_stat::{FileStat, file_stats};
use trunk_git::git_path::GitPath;
use trunk_git::status::{ChangedFile, changed_files};

use super::FileDiff;
use super::delta::diff_one_file;
use super::side_content::DiffSource;

#[derive(Debug, Clone, Copy)]
pub struct Comparison {
    /// `None` is a tree with no files, which is what stands before a root commit.
    pub base: Option<CommitId>,
    pub target: CommitId,
}

impl Comparison {
    /// # Errors
    ///
    /// Returns the git error when either commit is missing or the diff will not build.
    pub fn files(self, repo: &git2::Repository) -> Result<Vec<ChangedFile>, TrunkError> {
        let diff = self.diff(repo, &DiffRequestOptions::default())?;

        Ok(changed_files(&diff))
    }

    /// # Errors
    ///
    /// Returns the git error when either commit is missing or the diff will not build.
    pub fn file(
        self,
        repo: &git2::Repository,
        file_path: &GitPath,
        options: &DiffRequestOptions,
    ) -> Result<Option<FileDiff>, TrunkError> {
        let diff = self.diff(repo, options)?;

        diff_one_file(&diff, repo, file_path, DiffSource::Commit, options)
    }

    /// # Errors
    ///
    /// Returns the git error when either commit is missing or the diff will not build.
    pub fn stat(self, repo: &git2::Repository) -> Result<Vec<FileStat>, TrunkError> {
        file_stats(&self.diff(repo, &DiffRequestOptions::default())?)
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
