use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{MergeLineSpans, highlighting};

/// The supplied path selects a grammar. This command does not read the file.
///
/// # Errors
///
/// Returns a spawn error if the highlighting task cannot be joined.
#[tauri::command]
pub async fn highlight_merge_output(
    activity: crate::activity::Activity,
    file_path: String,
    text: String,
) -> Result<Option<MergeLineSpans>, TrunkError> {
    on_repository::blocking(&activity, move || Ok(highlighting::text(&file_path, &text))).await
}
