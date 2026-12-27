use trunk_git::diff::{DiffRequestOptions, staged_diff, unstaged_view_diff};
use trunk_git::error::TrunkError;

use super::FileDiff;
use super::delta::{diff_before_highlighting, diff_one_file};
use super::side_content::DiffSource;
use super::side_content::SideContent;

/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn unstaged_file(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, options)?;

    diff_one_file(
        &diff,
        repo,
        file_path.as_bytes(),
        DiffSource::Unstaged,
        options,
    )
}

/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn unstaged_diff_for_highlighting(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Option<(FileDiff, SideContent)>, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, options)?;

    diff_before_highlighting(
        &diff,
        repo,
        file_path.as_bytes(),
        DiffSource::Unstaged,
        options,
    )
}

/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn staged_file(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let diff = staged_diff(repo, options)?;

    diff_one_file(
        &diff,
        repo,
        file_path.as_bytes(),
        DiffSource::Staged,
        options,
    )
}
