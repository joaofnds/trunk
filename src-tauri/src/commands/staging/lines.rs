use tauri::State;
use trunk_git::diff::{DiffRequestOptions, head_tree, new_diff_options, unstaged_view_diff};
use trunk_git::error::TrunkError;
use trunk_git::staging::LineSelection;
use ts_rs::TS;

use super::on_repository;
use crate::shown_hunk::ShownHunk;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stage_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::read(&activity, &state, move |repos| {
        stage_lines_inner(
            &path,
            &file_path,
            &hunk,
            LineSelection::Lines(&line_indices),
            repos,
            &options,
        )
    })
    .await
}

/// Stage selected lines of the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stale_hunk` when the file no
/// longer has the hunk the view showed, `patch_parse_failed` when the rebuilt patch will not
/// parse, and `line_apply_failed` when it will not apply.
pub fn stage_lines_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    selection: LineSelection<'_>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        trunk_git::staging::stage_lines(
            repo,
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            selection,
            options,
        )?;

        unstaged_outcome(repo, file_path)
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::read(&activity, &state, move |repos| {
        unstage_lines_inner(
            &path,
            &file_path,
            &hunk,
            LineSelection::Lines(&line_indices),
            repos,
            &options,
        )
    })
    .await
}

/// Unstage selected lines of the hunk the view showed from a file's staged diff.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stale_hunk` when the file no
/// longer has the hunk the view showed, `patch_parse_failed` when the rebuilt patch will not
/// parse, and `line_apply_failed` when it will not apply.
pub fn unstage_lines_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    selection: LineSelection<'_>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        trunk_git::staging::unstage_lines(
            repo,
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            selection,
            options,
        )?;

        staged_outcome(repo, file_path)
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::read(&activity, &state, move |repos| {
        discard_lines_inner(
            &path,
            &file_path,
            &hunk,
            LineSelection::Lines(&line_indices),
            repos,
            &options,
        )
    })
    .await
}

/// Throw away selected lines of the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stale_hunk` when the file no
/// longer has the hunk the view showed, `patch_parse_failed` when the rebuilt patch will not
/// parse, and `line_apply_failed` when it will not apply.
pub fn discard_lines_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    selection: LineSelection<'_>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        trunk_git::staging::discard_lines(
            repo,
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            selection,
            options,
        )?;

        unstaged_outcome(repo, file_path)
    })
}

/// What a hunk or line action leaves of the file on the side it acted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
pub struct LineActionOutcome {
    /// Whether the file still differs on that side, counting the whitespace and mode
    /// changes the view can hide, so the view moves on only from a file that is done.
    pub file_still_changed: bool,
}

fn unstaged_outcome(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<LineActionOutcome, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, &DiffRequestOptions::default())?;

    Ok(LineActionOutcome {
        file_still_changed: diff.deltas().len() > 0,
    })
}

fn staged_outcome(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<LineActionOutcome, TrunkError> {
    let mut opts = new_diff_options();
    opts.pathspec(file_path);
    opts.disable_pathspec_match(true);

    let diff = repo.diff_tree_to_index(head_tree(repo)?.as_ref(), None, Some(&mut opts))?;

    Ok(LineActionOutcome {
        file_still_changed: diff.deltas().len() > 0,
    })
}
