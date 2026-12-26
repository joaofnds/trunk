use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::operation::interactive_rebase::{RebaseSource, RebaseTodoAction, start};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn start_interactive_rebase<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    source: RebaseSource,
    base_oid: Option<CommitId>,
    todo_items: Vec<RebaseTodoAction>,
    app: AppHandle<R>,
) -> Result<Outcome, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        start(repo, &source, base_oid, &todo_items, user_git::command)
    })
    .await
}
