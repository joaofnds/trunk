use tauri::State;
use trunk_git::diff::{DiffRequestOptions, staged_diff, unstaged_view_diff};
use trunk_git::error::TrunkError;

use super::file_diff::{DiffSource, diff_at_index, diff_one_file};
use super::highlighting::enrich_file_diffs;
use super::side_content::SideContent;
use crate::state::{OpenRepos, RepoState};
use crate::types::FileDiff;

/// The unstaged diff and the source text available to its highlighter.
///
/// # Errors
///
/// Returns the same errors as [`diff_unstaged_inner`].
pub fn unstaged_diff_for_highlighting(
    path: &str,
    file_path: &str,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<(Vec<FileDiff>, Vec<SideContent>), TrunkError> {
    let repo = state_map.open(path)?;
    let diff = unstaged_view_diff(&repo, file_path, options)?;

    (0..diff.deltas().len())
        .map(|index| diff_at_index(&diff, index, &repo, DiffSource::Unstaged))
        .collect()
}

/// One file's unstaged diff, index to working tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the diff
/// will not build.
pub fn diff_unstaged_inner(
    path: &str,
    file_path: &str,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let (mut files, sides) = unstaged_diff_for_highlighting(path, file_path, state_map, options)?;

    enrich_file_diffs(&mut files, &sides);

    Ok(files)
}

/// One file's staged diff, HEAD to index.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the diff
/// will not build.
pub fn diff_staged_inner(
    path: &str,
    file_path: &str,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let diff = staged_diff(&repo, options)?;
    diff_one_file(&diff, &repo, file_path.as_bytes(), DiffSource::Staged)
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn diff_unstaged(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || diff_unstaged_inner(&path, &file_path, &state_map, &options))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn diff_staged(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || diff_staged_inner(&path, &file_path, &state_map, &options))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}
