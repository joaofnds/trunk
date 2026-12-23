use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{Comparison, FileDiff};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_compare_files(
    activity: crate::activity::Activity,
    path: String,
    base_oid: Option<CommitId>,
    target_oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        let comparison = Comparison {
            base: base_oid,
            target: target_oid,
        };

        comparison.files(repo)
    })
    .await
}
