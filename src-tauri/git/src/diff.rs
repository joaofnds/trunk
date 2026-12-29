use serde::Deserialize;
use ts_rs::TS;

use crate::error::{Code, TrunkError};
use crate::head;
use crate::intent_to_add;
use crate::working_tree_diff::index_to_working_tree;

mod hidden_whitespace;
mod hunk;
pub mod renames;

pub use hidden_whitespace::hidden_whitespace_changes;
pub use hunk::{Hunk, Line, Origin, PatchFile, hunks_of};
use renames::{Sides, paired_diff};

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DiffRequestOptions {
    #[serde(default = "default_context_lines")]
    pub context_lines: u32,
    #[serde(default)]
    pub ignore_whitespace: bool,
    #[serde(default)]
    pub show_full_file: bool,
}

impl Default for DiffRequestOptions {
    fn default() -> Self {
        Self {
            context_lines: default_context_lines(),
            ignore_whitespace: false,
            show_full_file: false,
        }
    }
}

const fn default_context_lines() -> u32 {
    3
}

/// Staging finds the hunk the view showed only in a diff built from the same options. The
/// indent heuristic matches git's own hunk boundaries.
#[must_use]
pub fn new_diff_options() -> git2::DiffOptions {
    let mut options = git2::DiffOptions::new();
    options.indent_heuristic(true);

    options
}

#[must_use]
pub fn workdir_diff_options(file_path: impl AsRef<[u8]>) -> git2::DiffOptions {
    let mut options = new_diff_options();
    options.pathspec(file_path.as_ref());
    options.disable_pathspec_match(true);
    options.include_untracked(true);
    options.recurse_untracked_dirs(true);
    options.show_untracked_content(true);

    options
}

/// # Errors
///
/// Returns the git error when the commit's or its parent's tree will not read, or the
/// diff will not build.
pub fn commit_diff<'r>(
    repo: &'r git2::Repository,
    commit: &git2::Commit<'r>,
    view: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let new = commit.tree()?;
    let old = if commit.parent_count() == 0 {
        None
    } else {
        Some(commit.parent(0)?.tree()?)
    };

    paired_diff(
        repo,
        Sides::Trees {
            old: old.as_ref(),
            new: Some(&new),
        },
        view,
    )
}

/// Never narrowed by a pathspec: that would strip a rename's old side before it could
/// be paired, leaving a caller acting on a whole-file add where the user saw a one-line
/// edit.
///
/// # Errors
///
/// Returns the git error when HEAD, its tree or the index will not read, or the diff
/// will not build.
pub fn staged_diff<'r>(
    repo: &'r git2::Repository,
    view: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let head = head::tree(repo)?;
    let index = intent_to_add::staged_index(repo)?;

    paired_diff(
        repo,
        Sides::Index {
            head: head.as_ref(),
            index: &index,
        },
        view,
    )
}

pub(crate) fn view_options(view: &DiffRequestOptions) -> git2::DiffOptions {
    let mut options = new_diff_options();
    apply_request_options(&mut options, view);

    options
}

/// libgit2 doubles the context in a C `long`, which has 32 bits on Windows, so any more
/// overflows there.
const WHOLE_FILE: u32 = i32::MAX.unsigned_abs() / 2;

/// These options move hunk boundaries, and a staging gesture finds the hunk the user saw
/// by its lines, so every staging path takes the view's options and comes through here.
fn apply_request_options(options: &mut git2::DiffOptions, request: &DiffRequestOptions) {
    let context = if request.show_full_file {
        WHOLE_FILE
    } else {
        request.context_lines
    };
    options.context_lines(context);
    options.ignore_whitespace(request.ignore_whitespace);
}

/// # Errors
///
/// Returns the git error when the index or the working tree will not read.
pub fn unstaged_view_diff<'r>(
    repo: &'r git2::Repository,
    file_path: impl AsRef<[u8]>,
    options: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    if file_path.as_ref().contains(&0) {
        return Err(TrunkError::new(
            Code::InvalidPath,
            "Git paths cannot contain NUL",
        ));
    }

    let mut diff_options = workdir_diff_options(file_path);
    apply_request_options(&mut diff_options, options);

    index_to_working_tree(repo, &mut diff_options)
}

/// `file_paths` are matched exactly, and none at all matches the whole working tree.
///
/// # Errors
///
/// Returns the git error when the index or the working tree will not read.
pub fn unstaged_diff_of<'r>(
    repo: &'r git2::Repository,
    file_paths: &[impl AsRef<[u8]>],
    options: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let mut diff_options = view_options(options);
    diff_options.disable_pathspec_match(true);
    for file_path in file_paths {
        diff_options.pathspec(file_path.as_ref());
    }

    index_to_working_tree(repo, &mut diff_options)
}

/// libgit2 holds a file that became a link as two, one removed and one added, and sorts
/// them either way. The removed one comes first here, as git shows it.
#[must_use]
pub fn file_indices(diff: &git2::Diff<'_>, file_path: &[u8]) -> Vec<usize> {
    let (removed, kept): (Vec<_>, Vec<_>) = diff
        .deltas()
        .enumerate()
        .filter(|(_, delta)| delta.new_file().path_bytes() == Some(file_path))
        .partition(|(_, delta)| delta.status() == git2::Delta::Deleted);
    if removed.is_empty() && kept.is_empty() {
        return diff
            .deltas()
            .position(|delta| delta.old_file().path_bytes() == Some(file_path))
            .into_iter()
            .collect();
    }

    removed
        .into_iter()
        .chain(kept)
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests;
