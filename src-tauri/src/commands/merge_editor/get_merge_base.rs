use tauri::State;
use trunk_git::conflict_resolution::{MergeBaseSelection, MergeBaseView, ShownBase};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::object_id::ObjectId;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_merge_base(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
    base_oid: ObjectId,
    selection: MergeBaseSelection,
    state: State<'_, RepoState>,
) -> Result<MergeBaseView, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        let shown = ShownBase {
            file: &file_path,
            blob: base_oid,
        };

        MergeBaseView::read(repo, shown, &selection)
    })
    .await
}
