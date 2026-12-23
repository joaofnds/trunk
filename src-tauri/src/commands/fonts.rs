use trunk_git::error::TrunkError;

use crate::fonts::{FontFamily, installed};

/// The families installed here, in the order the system sorts them. Only macOS is
/// asked, so the list is empty anywhere else.
///
/// # Errors
///
/// Returns why when the read could not be run to its end.
#[tauri::command]
pub async fn list_fonts(
    activity: crate::activity::Activity,
) -> Result<Vec<FontFamily>, TrunkError> {
    activity.run_blocking(|| Ok(installed())).await
}
