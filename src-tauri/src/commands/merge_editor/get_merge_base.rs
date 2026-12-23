use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{MergeBaseSelection, MergeBaseView, ShownBase};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_merge_base(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    base_oid: String,
    selection: Option<MergeBaseSelection>,
    state: State<'_, RepoState>,
) -> Result<MergeBaseView, TrunkError> {
    let blob = git2::Oid::from_str(&base_oid)?;

    on_repository::run(&activity, &state, path, move |repo| {
        let shown = ShownBase {
            file: &file_path,
            blob,
        };

        MergeBaseView::read(repo, shown, selection.as_ref())
    })
    .await
}
