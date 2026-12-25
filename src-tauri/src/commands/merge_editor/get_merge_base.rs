use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::object_id::ObjectId;

use super::on_repository;
use crate::merge_editor::{MergeBaseSelection, MergeBaseView, ShownBase};
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_merge_base(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    base_oid: ObjectId,
    selection: Option<MergeBaseSelection>,
    state: State<'_, RepoState>,
) -> Result<MergeBaseView, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        let shown = ShownBase {
            file: &file_path,
            blob: base_oid,
        };

        MergeBaseView::read(repo, shown, selection.as_ref())
    })
    .await
}
