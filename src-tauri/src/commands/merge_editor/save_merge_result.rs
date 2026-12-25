use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{self, Draft};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn save_merge_result<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: String,
    content: String,
    expected_revision: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_files(&activity, &app, path, move |repo| {
        let draft = Draft {
            text: &content,
            revision: &expected_revision,
        };

        merge_editor::save(repo, &file_path, draft)
    })
    .await
}
