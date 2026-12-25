use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::resolve;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn resolve_ref(
    activity: crate::activity::Activity,
    path: RepoPath,
    ref_name: String,
    state: State<'_, RepoState>,
) -> Result<CommitId, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        resolve::commit_named(repo, &ref_name)
    })
    .await
}
