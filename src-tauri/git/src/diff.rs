//! How every diff Trunk shows, counts or stages against is built: the base options, the
//! view's options layered on them, the rename pairing, and the commit, staged and
//! unstaged diffs built from them.

use serde::Deserialize;
use ts_rs::TS;

use crate::error::{Code, TrunkError};
use crate::renames::{Sides, paired_diff};
use crate::working_tree_diff::index_to_working_tree;

mod hunk;

pub use hunk::{Hunk, Line, Origin, PatchFile, hunks_of};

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

const fn default_context_lines() -> u32 {
    3
}

impl Default for DiffRequestOptions {
    fn default() -> Self {
        Self {
            context_lines: 3,
            ignore_whitespace: false,
            show_full_file: false,
        }
    }
}

/// Whether HEAD names a branch with no commit yet.
#[must_use]
pub fn is_head_unborn(repo: &git2::Repository) -> bool {
    match repo.head() {
        Err(e) => e.code() == git2::ErrorCode::UnbornBranch,
        Ok(_) => false,
    }
}

/// HEAD's tree, or none on a branch with no commit yet.
///
/// # Errors
///
/// Returns the git error when HEAD will not read or its commit holds no tree.
pub fn head_tree(repo: &git2::Repository) -> Result<Option<git2::Tree<'_>>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(head.peel_to_tree()?)),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Every diff Trunk computes starts here.
///
/// The indent heuristic matches git CLI's default hunk boundaries; staging
/// builds from the same base, and receives the same `DiffRequestOptions` the
/// view was rendered with, so it finds the hunk the view showed.
#[must_use]
pub fn new_diff_options() -> git2::DiffOptions {
    let mut opts = git2::DiffOptions::new();
    opts.indent_heuristic(true);
    opts
}

/// Diff options for one file's workdir diff, untracked content included.
///
/// Display (`file_diff::unstaged_file`) and staging both build from here, and both
/// layer the request's options on top; the two must see the same deltas *and*
/// the same hunk boundaries for staging to find the hunk the view showed.
#[must_use]
pub fn workdir_diff_opts(file_path: impl AsRef<[u8]>) -> git2::DiffOptions {
    let mut opts = new_diff_options();
    opts.pathspec(file_path.as_ref());
    opts.disable_pathspec_match(true);
    opts.include_untracked(true);
    opts.recurse_untracked_dirs(true);
    opts.show_untracked_content(true);
    opts
}

/// A commit's diff against its first parent, or against the empty tree when it
/// is a root. Renames are already paired, so callers see the same deltas
/// whether they walk the lines or only read `stats()`.
///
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

/// The index's diff against HEAD, or against the empty tree on an unborn
/// branch, with renames already paired, as in `commit_diff`.
///
/// It is the diff the view shows and the one a staging gesture looks for the
/// shown hunk in, both under the view's options.
///
/// It is deliberately not narrowed by a pathspec: that would strip a rename's
/// old side before it could be paired, leaving a caller acting on a whole-file
/// add where the user saw a one-line edit. Callers pick their delta out of the
/// whole diff instead.
///
/// # Errors
///
/// Returns the git error when HEAD, its tree or the index will not read, or the diff
/// will not build.
pub fn staged_diff<'r>(
    repo: &'r git2::Repository,
    view: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let head = head_tree(repo)?;
    let mut index = repo.index()?;
    index.read(false)?;

    paired_diff(
        repo,
        Sides::Index {
            head: head.as_ref(),
            index: &index,
        },
        view,
    )
}

/// The options for a diff shown under `view`.
pub(crate) fn view_options(view: &DiffRequestOptions) -> git2::DiffOptions {
    let mut opts = new_diff_options();
    apply_request_options(&mut opts, view);
    opts
}

/// Layer a request's view options onto a diff's base options.
///
/// Both `context_lines` and `ignore_whitespace` move hunk *boundaries*, not
/// just their line spans: ignoring whitespace drops whitespace-only hunks
/// entirely, and a wide context merges neighbouring hunks into one. A staging
/// gesture finds the hunk the user saw by its lines, so it only finds it in a
/// diff built with the same options, which is why every staging path takes the
/// view's options and comes through here rather than diffing with the defaults.
fn apply_request_options(opts: &mut git2::DiffOptions, req: &DiffRequestOptions) {
    let context = if req.show_full_file {
        100_000 // practical cap for full-file view
    } else {
        req.context_lines
    };
    opts.context_lines(context);
    opts.ignore_whitespace(req.ignore_whitespace);
}

/// One file's unstaged diff, index → workdir, under the view's options: the diff
/// the view shows and the one a staging gesture looks for the shown hunk in.
///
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

    let mut opts = workdir_diff_opts(file_path);
    apply_request_options(&mut opts, options);
    index_to_working_tree(repo, &mut opts)
}

/// Where `diff` holds the file at `file_path`: the delta naming it on its new side or,
/// failing that, on its old side, so a renamed file is found by either of its paths.
/// None when `diff` did not change it.
#[must_use]
pub fn file_index(diff: &git2::Diff<'_>, file_path: &[u8]) -> Option<usize> {
    diff.deltas()
        .position(|delta| delta.new_file().path_bytes() == Some(file_path))
        .or_else(|| {
            diff.deltas()
                .position(|delta| delta.old_file().path_bytes() == Some(file_path))
        })
}

#[cfg(test)]
mod tests;
