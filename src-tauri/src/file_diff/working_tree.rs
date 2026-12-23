use trunk_git::diff::{DiffRequestOptions, staged_diff, unstaged_view_diff};
use trunk_git::error::TrunkError;

use super::FileDiff;
use super::delta::{DiffSource, diff_at_index, diff_one_file};
use super::highlighting::enrich_file_diffs;
use super::side_content::SideContent;

/// One file's unstaged diff, index to working tree.
///
/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn unstaged_file(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let (mut files, sides) = unstaged_diff_for_highlighting(repo, file_path, options)?;
    enrich_file_diffs(&mut files, &sides);

    Ok(files)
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
) -> Result<(Vec<FileDiff>, Vec<SideContent>), TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, options)?;

    (0..diff.deltas().len())
        .map(|index| diff_at_index(&diff, index, repo, DiffSource::Unstaged))
        .collect()
}

/// One file's staged diff, HEAD to index.
///
/// # Errors
///
/// Returns the git error when the diff will not build.
pub fn staged_file(
    repo: &git2::Repository,
    file_path: &str,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let diff = staged_diff(repo, options)?;

    diff_one_file(&diff, repo, file_path.as_bytes(), DiffSource::Staged)
}
