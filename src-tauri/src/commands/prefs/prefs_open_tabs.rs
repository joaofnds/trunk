use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::resolve_data_dir;
use crate::activity::ActivityState;
use crate::preferences::{Preferences, TabSession};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn prefs_open_tabs<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<TabSession, TrunkError> {
    let data_dir = resolve_data_dir(&app)?;
    app.state::<ActivityState>().wait_for_tab_saves().await;

    activity
        .run_blocking(move || app.state::<Preferences>().open_tabs(&data_dir))
        .await
}
