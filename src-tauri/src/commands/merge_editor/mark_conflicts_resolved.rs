use tauri::{AppHandle, Runtime};
use trunk_git::conflict_resolution::{ConfirmedFile, mark_resolved};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn mark_conflicts_resolved<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    files: Vec<ConfirmedFile>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_files(&activity, &app, path, move |repo| {
        mark_resolved(repo, &files, user_git::command)
    })
    .await
}
