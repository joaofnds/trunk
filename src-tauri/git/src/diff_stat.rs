use std::collections::HashSet;

use git2::{Delta, Patch, Repository};
use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::diff::{self, DiffRequestOptions};
use crate::error::TrunkError;
use crate::git_path::git_path;
use crate::intent_to_add;
use crate::sparse_checkout;
use crate::status::changed_files;
use crate::working_tree_diff::index_to_working_tree;

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct DiffStat {
    pub insertions: usize,
    pub deletions: usize,
    pub files_changed: usize,
}

impl DiffStat {
    /// # Errors
    ///
    /// Returns the git error when the commit is missing or its diff will not build.
    pub fn of_commit(repo: &Repository, oid: CommitId) -> Result<Self, TrunkError> {
        let commit = repo.find_commit(oid.oid())?;

        Self::of(&diff::commit_diff(
            repo,
            &commit,
            &DiffRequestOptions::default(),
        )?)
    }

    /// # Errors
    ///
    /// Returns the git error when the diff will not count its lines.
    pub fn of(diff: &git2::Diff<'_>) -> Result<Self, TrunkError> {
        let stats = diff.stats()?;

        Ok(Self {
            insertions: stats.insertions(),
            deletions: stats.deletions(),
            files_changed: changed_files(diff).len(),
        })
    }

    /// The working tree's staged and unstaged changes together, an untracked file's lines
    /// counted as insertions.
    ///
    /// A file both staged and unstaged counts once, so the file count matches the badges
    /// beside it, which come from `crate::status`.
    ///
    /// # Errors
    ///
    /// Returns the git error when either diff will not build.
    pub fn of_working_tree(repo: &Repository) -> Result<Self, TrunkError> {
        let staged = diff::staged_diff(repo, &DiffRequestOptions::default())?;

        let mut unstaged_opts = diff::new_diff_options();
        unstaged_opts.include_untracked(true);
        unstaged_opts.recurse_untracked_dirs(true);
        unstaged_opts.show_untracked_content(true);
        let unstaged = index_to_working_tree(repo, &mut unstaged_opts)?;

        let index = repo.index()?;
        let mut changed_paths = HashSet::new();
        for path in intent_to_add::marked(&index) {
            changed_paths.insert(git_path(&path)?.to_path_buf());
        }
        let mut insertions = 0;
        let mut deletions = 0;
        for diff in [&staged, &unstaged] {
            for (position, delta) in diff.deltas().enumerate() {
                let Some(path) = delta.new_file().path().or_else(|| delta.old_file().path()) else {
                    continue;
                };

                if delta.status() == Delta::Deleted && sparse_checkout::leaves_out(&index, path) {
                    continue;
                }

                changed_paths.insert(path.to_path_buf());
                if let Some(patch) = Patch::from_diff(diff, position)? {
                    let (_context, inserted, deleted) = patch.line_stats()?;
                    insertions += inserted;
                    deletions += deleted;
                }
            }
        }

        Ok(Self {
            insertions,
            deletions,
            files_changed: changed_paths.len(),
        })
    }
}

#[cfg(test)]
mod tests;
