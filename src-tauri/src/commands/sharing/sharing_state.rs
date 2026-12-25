use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::{host, mac};
use crate::sharing::{State, read};

#[tauri::command]
pub(crate) async fn sharing_state<R: Runtime>(
    _activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<State, TrunkError> {
    let host = host(&app)?;

    Ok(read(&mac(&app), &host).await)
}
