//! How every diff Trunk shows, counts or stages against is built: the base options, the
//! view's options layered on them, the rename pairing, and the commit, staged and
//! unstaged diffs built from them.

use serde::Deserialize;
use std::sync::Arc;
use ts_rs::TS;

use crate::error::{Code, TrunkError};
use crate::renames::{Sides, paired_diff};
use crate::working_tree_diff::index_to_working_tree;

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
/// view was rendered with, so it finds the hunk the view showed (TRUNK-73).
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
/// view's options and comes through here rather than diffing with the defaults
/// (TRUNK-73).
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

/// Which side of a hunk a line is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Context,
    Add,
    Delete,
    /// Git's note that a side ends without a newline.
    NoNewline,
}

/// One line of a hunk as git holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub origin: Origin,
    /// The bytes git holds for the line, its newline included, which need not be UTF-8.
    pub content: Vec<u8>,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
}

/// The path and mode a patch can create, move or remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchFile {
    pub path: Vec<u8>,
    pub mode: u32,
}

impl PatchFile {
    fn of(file: &git2::DiffFile<'_>) -> Option<Arc<Self>> {
        if !file.exists() {
            return None;
        }

        Some(Arc::new(Self {
            path: file.path_bytes()?.to_vec(),
            mode: file.mode().into(),
        }))
    }
}

/// One hunk of a file's patch, with its lines in libgit2's patch order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// A patch can move a file. The same lines under a new name are a different action.
    pub old_file: Option<Arc<PatchFile>>,
    pub new_file: Option<Arc<PatchFile>>,
    /// The `@@ -a,b +c,d @@` line as git writes it, with its newline.
    pub header: Vec<u8>,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<Line>,
}

impl Line {
    /// The line libgit2 reports.
    ///
    /// EOFNL markers ('<', '>', '=') carry line numbers too (probed, git2 0.21),
    /// which name no line of either file, so they carry none here. They keep their
    /// seat in the hunk because staging addresses lines by their index in it, which
    /// is libgit2's own patch line index.
    #[must_use]
    pub fn of(line: &git2::DiffLine<'_>) -> Self {
        let raw_origin = line.origin();
        let origin = match raw_origin {
            '+' => Origin::Add,
            '-' => Origin::Delete,
            '<' | '>' | '=' => Origin::NoNewline,
            _ => Origin::Context,
        };
        let (old_lineno, new_lineno) = if matches!(raw_origin, '+' | '-' | ' ') {
            (line.old_lineno(), line.new_lineno())
        } else {
            (None, None)
        };

        Self {
            origin,
            content: line.content().to_vec(),
            old_lineno,
            new_lineno,
        }
    }
}

impl Hunk {
    /// Whether this is the hunk a view showed as `shown`: the same lines, starting on the
    /// same line of the old side.
    ///
    /// The old side is the one an edit elsewhere usually leaves in place, since the
    /// working tree changes under an unstaged diff and the index under a staged one. An
    /// edit to the old side above the hunk moves its start, and the hunk then reads as
    /// another rather than a guess.
    #[must_use]
    pub fn is_shown_as(&self, shown: &Self) -> bool {
        self.old_start == shown.old_start
            && self.old_file == shown.old_file
            && self.new_file == shown.new_file
            && self.lines.len() == shown.lines.len()
            && self
                .lines
                .iter()
                .zip(&shown.lines)
                .all(|(line, shown)| line.origin == shown.origin && line.content == shown.content)
    }

    /// The index of every added or deleted line, which is the whole hunk to act on.
    #[must_use]
    pub fn changed_lines(&self) -> Vec<u32> {
        (0..)
            .zip(&self.lines)
            .filter(|(_, line)| matches!(line.origin, Origin::Add | Origin::Delete))
            .map(|(index, _)| index)
            .collect()
    }
}

/// Every hunk of one patch, with its lines.
///
/// # Errors
///
/// Returns the git error when a hunk or a line will not read.
pub fn hunks_of(patch: &git2::Patch<'_>) -> Result<Vec<Hunk>, TrunkError> {
    let delta = patch.delta();
    let old_file = PatchFile::of(&delta.old_file());
    let new_file = PatchFile::of(&delta.new_file());
    let mut hunks = Vec::with_capacity(patch.num_hunks());

    for hunk_index in 0..patch.num_hunks() {
        let (hunk, line_count) = patch.hunk(hunk_index)?;
        let mut read = Hunk {
            old_file: old_file.clone(),
            new_file: new_file.clone(),
            header: hunk.header().to_vec(),
            old_start: hunk.old_start(),
            old_lines: hunk.old_lines(),
            new_start: hunk.new_start(),
            new_lines: hunk.new_lines(),
            lines: Vec::with_capacity(line_count),
        };
        for line_index in 0..line_count {
            read.lines
                .push(Line::of(&patch.line_in_hunk(hunk_index, line_index)?));
        }
        hunks.push(read);
    }

    Ok(hunks)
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
