use trunk_git::error::TrunkError;

use crate::fonts::{FontFamily, installed};

#[tauri::command]
pub(crate) async fn list_fonts(
    activity: crate::activity::Activity,
) -> Result<Vec<FontFamily>, TrunkError> {
    activity.run_blocking(|| Ok(installed())).await
}
