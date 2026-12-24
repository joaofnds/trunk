use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use crate::data_folder;
use crate::preferences::Preferences;

#[tauri::command]
pub(crate) async fn prefs_set<R: Runtime>(
    activity: crate::activity::Activity,
    key: String,
    value: Value,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let data_dir = data_folder::of(&app)?;

    activity
        .run_blocking(move || app.state::<Preferences>().set(&data_dir, key, value))
        .await
}
