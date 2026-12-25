use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::stash::{self, Stash};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
pub struct StashEntry {
    pub index: usize,
    pub name: String,
    pub short_name: String,
    pub oid: CommitId,
    pub parent_oid: Option<CommitId>,
}

impl From<Stash> for StashEntry {
    fn from(stash: Stash) -> Self {
        Self {
            index: stash.index,
            short_name: stash.label(),
            name: stash.message,
            oid: stash.oid,
            parent_oid: stash.parent_oid,
        }
    }
}

#[tauri::command]
pub(crate) async fn list_stashes(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<Vec<StashEntry>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        Ok(stash::list(repo)?
            .into_iter()
            .map(StashEntry::from)
            .collect())
    })
    .await
}
