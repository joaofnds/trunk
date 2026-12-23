use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::interactive_rebase::{
    RebaseSource, RebaseStartResult, RebaseTodoAction, start,
};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn start_interactive_rebase<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    source: RebaseSource,
    base_oid: Option<CommitId>,
    todo_items: Vec<RebaseTodoAction>,
    app: AppHandle<R>,
) -> Result<RebaseStartResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        start(repo, &source, base_oid, &todo_items)
    })
    .await
}
