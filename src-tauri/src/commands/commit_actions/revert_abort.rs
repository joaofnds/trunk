use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::Sequencer;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn revert_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        Sequencer::Revert.abort(repo)
    })
    .await
}
