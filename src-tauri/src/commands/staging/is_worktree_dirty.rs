use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::status::worktree_dirty;

use super::on_repository;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn is_worktree_dirty(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| Ok(worktree_dirty(repo))).await
}
