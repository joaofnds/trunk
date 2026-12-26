use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::push_target::PushTarget;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;
use crate::user_git;

#[tauri::command]
pub(crate) async fn get_push_target(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<PushTarget, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        PushTarget::read(repo, user_git::command)
    })
    .await
}
