use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::undo::{self, CommitToUndo};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn commit_to_undo(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<Option<CommitToUndo>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| undo::commit_to_undo(repo)).await
}
