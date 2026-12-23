use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::diff_stat::DiffStat;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_wip_diff_stats(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<DiffStat, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        DiffStat::of_working_tree(repo)
    })
    .await
}
