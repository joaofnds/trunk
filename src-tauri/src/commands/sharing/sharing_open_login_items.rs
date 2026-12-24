use trunk_git::error::TrunkError;

use crate::sharing::open_login_items;

/// Open System Settings at Login Items, where the user turned the listener off.
#[tauri::command]
pub(crate) async fn sharing_open_login_items(
    _activity: crate::activity::Activity,
) -> Result<(), TrunkError> {
    open_login_items().await
}
