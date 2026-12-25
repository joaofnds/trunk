use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn can_take_sides(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        merge_editor::can_take_sides(repo, &file_path)
    })
    .await
}
