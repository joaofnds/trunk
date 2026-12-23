use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

use crate::diff::{DiffRequestOptions, new_diff_options, unstaged_view_diff};
use crate::error::TrunkError;
use crate::head;

/// What a hunk or line action leaves of the file on the side it acted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct LineActionOutcome {
    /// Whether the file still differs on that side, counting the whitespace and mode
    /// changes the view can hide, so the view moves on only from a file that is done.
    pub file_still_changed: bool,
}

impl LineActionOutcome {
    pub(super) fn unstaged(repo: &Repository, file_path: &[u8]) -> Result<Self, TrunkError> {
        let diff = unstaged_view_diff(repo, file_path, &DiffRequestOptions::default())?;

        Ok(Self {
            file_still_changed: diff.deltas().len() > 0,
        })
    }

    pub(super) fn staged(repo: &Repository, file_path: &[u8]) -> Result<Self, TrunkError> {
        let mut opts = new_diff_options();
        opts.pathspec(file_path);
        opts.disable_pathspec_match(true);

        let diff = repo.diff_tree_to_index(head::tree(repo)?.as_ref(), None, Some(&mut opts))?;

        Ok(Self {
            file_still_changed: diff.deltas().len() > 0,
        })
    }
}
