use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{MergeLineSpans, highlighting};
use crate::syntax::FileName;

#[tauri::command]
pub(crate) async fn highlight_merge_output(
    activity: crate::activity::Activity,
    file_path: String,
    text: String,
) -> Result<Option<MergeLineSpans>, TrunkError> {
    on_repository::blocking(&activity, move || {
        Ok(highlighting::text(FileName::of(&file_path), &text))
    })
    .await
}
