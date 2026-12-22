use tauri::{AppHandle, Manager, Runtime};

use super::Machines;
use super::window::telling;

/// Try once more to connect to `machine`, which the window was told is not connected.
///
/// The window hears how that went as `machine-connection-changed`. It runs on the
/// blocking pool, since it waits for the connection.
///
/// # Errors
///
/// Returns why when the try could not be run to its end.
#[tauri::command]
pub async fn reconnect_machine<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
) -> Result<(), String> {
    activity
        .spawn_blocking(move || {
            app.state::<Machines>().reconnect(&machine, telling(&app));
        })
        .await
        .map_err(|_| "Connecting to the machine stopped unexpectedly".into())
}
