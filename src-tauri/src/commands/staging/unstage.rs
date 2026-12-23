use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::staging::unstage_paths;

use super::on_repository;
use crate::git_path::GitPath;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        unstage_file_inner(&path, &file_path, repos)
    })
    .await
}

/// Restore one path in the index to its HEAD state.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the index
/// will not update.
pub fn unstage_file_inner(
    path: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    unstage_files_inner(path, &[file_path], state_map)
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_files(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        unstage_files_inner(&path, &file_paths, repos)
    })
    .await
}

/// Restore several paths in the index to their HEAD state.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the index
/// will not update.
pub fn unstage_files_inner(
    path: &str,
    file_paths: &[impl AsRef<[u8]>],
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }
    state_map.hold_for_writing(path, |repo| unstage_paths(repo, file_paths))
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_all(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        unstage_all_inner(&path, repos)
    })
    .await
}

/// Unstages every staged file, leaving a conflicted one for the user to resolve.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when HEAD or
/// the index will not read or update.
pub fn unstage_all_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    state_map.hold_for_writing(path, trunk_git::staging::unstage_all)
}
