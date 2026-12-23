use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::{host, mac, waits};
use crate::sharing::{TurnedOff, one_at_a_time, turn_off};

/// Turn sharing off, and say how it stands then and what was left.
///
/// # Errors
///
/// Returns why when this Trunk cannot tell where it runs from.
#[tauri::command]
pub async fn sharing_turn_off<R: Runtime>(
    _activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<TurnedOff, TrunkError> {
    let host = host(&app)?;
    let mac = mac(&app);
    let waits = waits();
    let step = Box::pin(turn_off(&mac, &host, &waits));

    Ok(one_at_a_time(step).await)
}
