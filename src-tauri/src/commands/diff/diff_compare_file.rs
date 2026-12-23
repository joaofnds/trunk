use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{Comparison, FileDiff};
use crate::git_path::GitPath;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn diff_compare_file(
    activity: crate::activity::Activity,
    path: String,
    base_oid: Option<CommitId>,
    target_oid: CommitId,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        let comparison = Comparison {
            base: base_oid,
            target: target_oid,
        };

        comparison.file(repo, &file_path, &options)
    })
    .await
}
