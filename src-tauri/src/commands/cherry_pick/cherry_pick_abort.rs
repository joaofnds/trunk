use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::sequencer::Sequencer;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn cherry_pick_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        Sequencer::CherryPick.abort(repo, user_git::command)
    })
    .await
}
