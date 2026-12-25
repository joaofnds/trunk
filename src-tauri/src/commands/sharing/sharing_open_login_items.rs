use trunk_git::error::TrunkError;

use crate::sharing::open_login_items;

#[tauri::command]
pub(crate) async fn sharing_open_login_items(
    _activity: crate::activity::Activity,
) -> Result<(), TrunkError> {
    open_login_items().await
}
