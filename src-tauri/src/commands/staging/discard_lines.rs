use tauri::State;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::shown_hunk::ShownHunk;
use trunk_git::staging::{self, LineActionOutcome, LineSelection};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn discard_lines(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        staging::discard_lines(
            repo,
            &file_path,
            |now| hunk.matches(now),
            LineSelection::Lines(&line_indices),
            &options,
        )
    })
    .await
}
