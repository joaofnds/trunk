use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::file_diff::{Comparison, FileDiff};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn diff_compare_file(
    activity: crate::activity::Activity,
    path: RepoPath,
    base_oid: Option<CommitId>,
    target_oid: CommitId,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Option<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        let comparison = Comparison {
            base: base_oid,
            target: target_oid,
        };

        comparison.file(repo, &file_path, &options)
    })
    .await
}
