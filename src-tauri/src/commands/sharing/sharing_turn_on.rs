use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::{host, mac, waits};
use crate::serve::secret::Secret;
use crate::sharing::{State, one_at_a_time, turn_on};

/// Turn sharing on, and say how it stands then.
///
/// # Errors
///
/// Returns why sharing is not on, in words a user is shown.
#[tauri::command]
pub async fn sharing_turn_on<R: Runtime>(
    _activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<State, TrunkError> {
    let host = host(&app)?;
    let secret = Secret::fresh().map_err(|error| {
        TrunkError::new(
            Code::IoError,
            format!("A secret for the listener could not be made: {error}"),
        )
    })?;
    let mac = mac(&app);
    let waits = waits();
    let step = Box::pin(turn_on(&mac, &host, &secret, &waits));

    one_at_a_time(step).await
}
