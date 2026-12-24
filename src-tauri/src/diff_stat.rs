use std::collections::HashSet;

use git2::{Delta, Patch, Repository};
use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::{self, DiffRequestOptions};
use trunk_git::error::TrunkError;
use trunk_git::sparse_checkout;
use trunk_git::working_tree_diff::index_to_working_tree;
use ts_rs::TS;

/// How much a commit or the working tree changes, for the graph's Diff column.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct DiffStat {
    pub insertions: usize,
    pub deletions: usize,
    pub files_changed: usize,
}

impl DiffStat {
    /// A commit's changes against its first parent, or against no files for a root commit.
    /// A pure move counts as no line changed, since renames are paired.
    ///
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

    /// How much `diff` changes, read without building the lines of each patch.
    ///
    /// # Errors
    ///
    /// Returns the git error when the diff cannot be counted.
    pub(crate) fn of(diff: &git2::Diff<'_>) -> Result<Self, TrunkError> {
        let stats = diff.stats()?;

        Ok(Self {
            insertions: stats.insertions(),
            deletions: stats.deletions(),
            files_changed: stats.files_changed(),
        })
    }

    /// The working tree's staged and unstaged changes together, an untracked file's lines
    /// counted as insertions.
    ///
    /// A file both staged and unstaged counts once, so the file count matches the badges
    /// beside it, which come from `trunk_git::status`.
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
