use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::interactive_rebase::{RebasePreviewTarget, RebaseTodo};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_rebase_todo(
    activity: crate::activity::Activity,
    path: String,
    target: RebasePreviewTarget,
    state: State<'_, RepoState>,
) -> Result<RebaseTodo, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        RebaseTodo::read(repo, &target)
    })
    .await
}
