use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::operation::commit::{self, AmendMessage, NewMessage};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn amend_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    message: Option<NewMessage>,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let message = message.map_or(AmendMessage::Keep, AmendMessage::Replace);

    on_repository::change(&activity, &app, path, move |repo| {
        commit::amend(repo, expected_head_oid, &message, user_git::command)
    })
    .await
}
