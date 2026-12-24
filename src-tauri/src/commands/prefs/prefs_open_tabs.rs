use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use crate::activity::ActivityState;
use crate::data_folder;
use crate::preferences::{Preferences, TabSession};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn prefs_open_tabs<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<TabSession, TrunkError> {
    let data_dir = data_folder::of(&app)?;
    app.state::<ActivityState>().wait_for_tab_saves().await;

    activity
        .run_blocking(move || app.state::<Preferences>().open_tabs(&data_dir))
        .await
}
