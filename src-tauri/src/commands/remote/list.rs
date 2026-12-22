use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_remotes(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<String>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        list_remotes_inner(&path, repos)
    })
    .await
}

/// The names of the repository's configured remotes.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error
/// when its config will not read.
pub fn list_remotes_inner(path: &str, state_map: &OpenRepos) -> Result<Vec<String>, TrunkError> {
    let repo = state_map.open(path)?;
    let names = repo.remotes()?;
    Ok(names.iter().flatten().flatten().map(String::from).collect())
}
