use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

use crate::diff::{DiffRequestOptions, new_diff_options, unstaged_view_diff};
use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::head;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct LineActionOutcome {
    /// Counts the whitespace and mode changes the view can hide, so the view moves on
    /// only from a file that is done.
    pub file_still_changed: bool,
}

impl LineActionOutcome {
    pub(super) fn unstaged(repo: &Repository, file_path: &GitPath) -> Result<Self, TrunkError> {
        let diff = unstaged_view_diff(repo, file_path, &DiffRequestOptions::default())?;

        Ok(Self {
            file_still_changed: diff.deltas().len() > 0,
        })
    }

    pub(super) fn staged(repo: &Repository, file_path: &GitPath) -> Result<Self, TrunkError> {
        let mut options = new_diff_options();
        options.pathspec(file_path.as_bytes());
        options.disable_pathspec_match(true);

        let diff = repo.diff_tree_to_index(head::tree(repo)?.as_ref(), None, Some(&mut options))?;

        Ok(Self {
            file_still_changed: diff.deltas().len() > 0,
        })
    }
}
