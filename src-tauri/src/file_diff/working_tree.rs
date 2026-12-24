use trunk_git::diff::{DiffRequestOptions, staged_diff, unstaged_view_diff};
use trunk_git::error::TrunkError;

use super::FileDiff;
use super::delta::{DiffSource, diff_before_highlighting, diff_one_file};
use super::side_content::SideContent;

/// One file's unstaged diff, index to working tree, or `None` where it has none.
///
/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn unstaged_file(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, options)?;

    diff_one_file(&diff, repo, file_path.as_bytes(), DiffSource::Unstaged)
}

/// One file's unstaged diff before it is highlighted, and the text of its two sides that
/// the highlighter reads.
///
/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn unstaged_diff_for_highlighting(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Option<(FileDiff, SideContent)>, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, options)?;

    diff_before_highlighting(&diff, repo, file_path.as_bytes(), DiffSource::Unstaged)
}

/// One file's staged diff, HEAD to index, or `None` where it has none.
///
/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn staged_file(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let diff = staged_diff(repo, options)?;

    diff_one_file(&diff, repo, file_path.as_bytes(), DiffSource::Staged)
}
