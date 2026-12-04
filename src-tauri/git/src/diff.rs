//! How every diff Trunk shows, counts or stages against is built: the base options, the
//! view's options layered on them, the rename pairing, and the commit, staged and
//! unstaged diffs built from them.

use serde::Deserialize;

use crate::error::TrunkError;

#[derive(Debug, Clone, Deserialize)]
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

/// Every diff Trunk computes starts here.
///
/// The indent heuristic matches git CLI's default hunk boundaries; staging
/// builds from the same base, and receives the same `DiffRequestOptions` the
/// view was rendered with, so it finds the hunk the view showed (TRUNK-73).
#[must_use]
pub fn new_diff_options() -> git2::DiffOptions {
    let mut opts = git2::DiffOptions::new();
    opts.indent_heuristic(true);
    opts
}

/// Diff options for one file's workdir diff, untracked content included.
///
/// Display (`diff_unstaged_inner`) and staging both build from here, and both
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

/// Pair a diff's add/delete deltas into renames, in place.
///
/// Every diff Trunk shows, counts, or stages against runs through here with the
/// same options, so one file cannot read as a rename in the view and as an
/// add-plus-delete in staging. libgit2's
/// defaults match git CLI's (50% similarity, renames only), which is what the
/// reference renderings in doc-44 show; copy detection stays off, as in git.
///
/// # Errors
///
/// Returns the git error when libgit2 cannot compare the deltas' contents.
pub fn detect_renames(diff: &mut git2::Diff) -> Result<(), TrunkError> {
    let mut find_opts = git2::DiffFindOptions::new();
    find_opts.renames(true);

    diff.find_similar(Some(&mut find_opts))?;
    Ok(())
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
    opts: &mut git2::DiffOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let commit_tree = commit.tree()?;

    let mut diff = if commit.parent_count() == 0 {
        repo.diff_tree_to_tree(None, Some(&commit_tree), Some(opts))?
    } else {
        let parent_tree = commit.parent(0)?.tree()?;
        repo.diff_tree_to_tree(Some(&parent_tree), Some(&commit_tree), Some(opts))?
    };
    detect_renames(&mut diff)?;

    Ok(diff)
}

/// The index's diff against HEAD, or against the empty tree on an unborn
/// branch. Renames are already paired, as in `commit_diff`.
///
/// # Errors
///
/// Returns the git error when HEAD, its tree or the index will not read, or the diff
/// will not build.
pub fn staged_diff<'r>(
    repo: &'r git2::Repository,
    opts: &mut git2::DiffOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let mut diff = if is_head_unborn(repo) {
        repo.diff_tree_to_index(None, None, Some(opts))?
    } else {
        let head_tree = repo.head()?.peel_to_tree()?;
        repo.diff_tree_to_index(Some(&head_tree), None, Some(opts))?
    };
    detect_renames(&mut diff)?;

    Ok(diff)
}

/// Layer a request's view options onto a diff's base options.
///
/// Both `context_lines` and `ignore_whitespace` move hunk *boundaries*, not
/// just their line spans: ignoring whitespace drops whitespace-only hunks
/// entirely, and a wide context merges neighbouring hunks into one. A staging
/// gesture finds the hunk the user saw by its lines, so it only finds it in a
/// diff built with the same options, which is why every staging path takes the
/// view's options and comes through here rather than diffing with the defaults
/// (TRUNK-73).
pub fn apply_request_options(opts: &mut git2::DiffOptions, req: &DiffRequestOptions) {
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
    let mut opts = workdir_diff_opts(file_path);
    apply_request_options(&mut opts, options);
    Ok(repo.diff_index_to_workdir(None, Some(&mut opts))?)
}

/// The staged diff, HEAD → index, under the view's options: the diff the view
/// shows and the one a staging gesture looks for the shown hunk in.
///
/// It is deliberately not narrowed by a pathspec: that would strip a rename's
/// old side before `find_similar` could pair it, leaving a caller acting on a
/// whole-file add where the user saw a one-line edit. Callers pick their delta
/// out of the whole diff instead.
///
/// # Errors
///
/// Returns whatever `staged_diff` returns.
pub fn staged_view_diff<'r>(
    repo: &'r git2::Repository,
    options: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let mut opts = new_diff_options();
    apply_request_options(&mut opts, options);
    staged_diff(repo, &mut opts)
}
