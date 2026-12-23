use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::resolve_data_dir;
use crate::preferences::Preferences;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn prefs_set<R: Runtime>(
    activity: crate::activity::Activity,
    key: String,
    value: Value,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let data_dir = resolve_data_dir(&app)?;

    activity
        .run_blocking(move || app.state::<Preferences>().set(&data_dir, key, value))
        .await
}
