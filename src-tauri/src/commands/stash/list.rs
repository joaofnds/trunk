use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::stash::{self, Stash};

use super::on_repository;
use crate::state::{OpenRepos, RepoState};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
pub struct StashEntry {
    pub index: usize,
    pub name: String,
    pub short_name: String,
    pub oid: String,
    pub parent_oid: Option<String>,
}

impl From<Stash> for StashEntry {
    fn from(stash: Stash) -> Self {
        Self {
            index: stash.index,
            short_name: stash.label(),
            name: stash.message,
            oid: stash.oid.to_string(),
            parent_oid: stash.parent_oid.map(|oid| oid.to_string()),
        }
    }
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_stashes(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<StashEntry>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        list_stashes_inner(&path, repos)
    })
    .await
}

/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the
/// stash list cannot be read.
pub fn list_stashes_inner(path: &str, repos: &OpenRepos) -> Result<Vec<StashEntry>, TrunkError> {
    let stashes = stash::list(&mut repos.open(path)?)?;

    Ok(stashes.into_iter().map(StashEntry::from).collect())
}
