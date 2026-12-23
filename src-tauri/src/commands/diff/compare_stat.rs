use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::diff_stat::DiffStat;
use crate::file_diff::Comparison;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn compare_stat(
    activity: crate::activity::Activity,
    path: String,
    base_oid: Option<CommitId>,
    target_oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<DiffStat, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        let comparison = Comparison {
            base: base_oid,
            target: target_oid,
        };

        comparison.stat(repo)
    })
    .await
}
