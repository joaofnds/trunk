use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::Machines;
use super::window::telling;

#[tauri::command]
pub(crate) async fn reconnect_machine<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
) -> Result<(), TrunkError> {
    activity
        .run_blocking(move || {
            app.state::<Machines>().reconnect(&machine, telling(&app));
            Ok(())
        })
        .await
}
