use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{MergeLineSpans, highlighting};
use crate::syntax::Extension;

/// The supplied path selects a grammar. This command does not read the file.
#[tauri::command]
pub(crate) async fn highlight_merge_output(
    activity: crate::activity::Activity,
    file_path: String,
    text: String,
) -> Result<Option<MergeLineSpans>, TrunkError> {
    on_repository::blocking(&activity, move || {
        Ok(highlighting::text(Extension::of(&file_path), &text))
    })
    .await
}
