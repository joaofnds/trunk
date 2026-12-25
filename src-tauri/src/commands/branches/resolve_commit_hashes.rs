use std::collections::HashMap;

use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::resolve;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn resolve_commit_hashes(
    activity: crate::activity::Activity,
    path: RepoPath,
    hashes: Vec<String>,
    state: State<'_, RepoState>,
) -> Result<HashMap<String, CommitId>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        resolve::commit_hashes(repo, &hashes)
    })
    .await
}
