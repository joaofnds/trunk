use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::{host, mac, waits};
use crate::sharing::{TurnedOff, one_at_a_time, turn_off};

#[tauri::command]
pub(crate) async fn sharing_turn_off<R: Runtime>(
    _activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<TurnedOff, TrunkError> {
    let host = host(&app)?;
    let mac = mac(&app);
    let waits = waits();
    let step = Box::pin(turn_off(&mac, &host, &waits));

    Ok(one_at_a_time(step).await)
}
