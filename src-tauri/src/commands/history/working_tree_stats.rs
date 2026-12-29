use tauri::State;
use trunk_git::diff_stat::DiffStat;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_wip_diff_stats(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<DiffStat, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        DiffStat::of_working_tree(repo)
    })
    .await
}
