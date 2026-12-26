use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::operation::interactive_rebase::{RebasePreviewTarget, RebaseTodo};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_rebase_todo(
    activity: crate::activity::Activity,
    path: RepoPath,
    target: RebasePreviewTarget,
    state: State<'_, RepoState>,
) -> Result<RebaseTodo, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        RebaseTodo::read(repo, &target)
    })
    .await
}
