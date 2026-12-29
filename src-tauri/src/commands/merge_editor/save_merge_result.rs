use tauri::{AppHandle, Runtime};
use trunk_git::conflict_resolution::{self, Draft};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn save_merge_result<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
    content: String,
    expected_revision: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_files(&activity, &app, path, move |repo| {
        let draft = Draft {
            text: &content,
            revision: &expected_revision,
        };

        conflict_resolution::save(repo, &file_path, draft, user_git::command)
    })
    .await
}
