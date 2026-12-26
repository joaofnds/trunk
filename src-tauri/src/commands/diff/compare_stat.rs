use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::Comparison;
use crate::repo_path::RepoPath;
use crate::state::RepoState;
use trunk_git::diff_stat::DiffStat;

#[tauri::command]
pub(crate) async fn compare_stat(
    activity: crate::activity::Activity,
    path: RepoPath,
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
