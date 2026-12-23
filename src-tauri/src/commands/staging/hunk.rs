use tauri::State;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::staging::LineSelection;

use super::lines::{
    LineActionOutcome, discard_lines_inner, stage_lines_inner, unstage_lines_inner,
};
use super::on_repository;
use crate::shown_hunk::ShownHunk;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stage_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::read(&activity, &state, move |repos| {
        stage_hunk_inner(&path, &file_path, &hunk, repos, &options)
    })
    .await
}

/// Stage the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// As `stage_lines_inner`, for every changed line of the hunk.
pub fn stage_hunk_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    stage_lines_inner(
        path,
        file_path,
        shown,
        LineSelection::WholeHunk,
        state_map,
        options,
    )
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::read(&activity, &state, move |repos| {
        unstage_hunk_inner(&path, &file_path, &hunk, repos, &options)
    })
    .await
}

/// Unstage the hunk the view showed from a file's staged diff.
///
/// # Errors
///
/// As `unstage_lines_inner`, for every changed line of the hunk.
pub fn unstage_hunk_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    unstage_lines_inner(
        path,
        file_path,
        shown,
        LineSelection::WholeHunk,
        state_map,
        options,
    )
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::read(&activity, &state, move |repos| {
        discard_hunk_inner(&path, &file_path, &hunk, repos, &options)
    })
    .await
}

/// Throw away the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// As `discard_lines_inner`, for every changed line of the hunk.
pub fn discard_hunk_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    discard_lines_inner(
        path,
        file_path,
        shown,
        LineSelection::WholeHunk,
        state_map,
        options,
    )
}
