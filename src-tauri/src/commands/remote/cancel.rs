use tauri::State;

use crate::state::RunningOp;

/// # Errors
///
/// Never returns an error. The `Result` is the shape every command shares.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn cancel_remote_op(
    _activity: crate::activity::Activity,
    path: String,
    running: State<'_, RunningOp>,
) -> Result<(), String> {
    let process = running.0.lock().unwrap().cancel(&path);
    if let Some(process) = process {
        process.stop();
    }
    Ok(())
}
