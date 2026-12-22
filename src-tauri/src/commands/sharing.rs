//! The Sharing section's commands: how sharing stands on this Mac, and turning it
//! on and off.

use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};
use tokio::time::Sleep;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

use crate::serve::secret::Secret;
use crate::sharing::agent::TIME_TO_STOP;
use crate::sharing::{
    self, Host, Mac, State, TurnedOff, Wait, Waits, one_at_a_time, read, turn_off, turn_on,
};

/// How long a listener launchd started is given to answer. It binds its port in
/// milliseconds, once dscl has listed the accounts.
const TIME_TO_LISTEN: Duration = Duration::from_secs(10);

/// How often a step that waits on the listener looks again.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

fn host<R: Runtime>(app: &AppHandle<R>) -> Result<Host, TrunkError> {
    sharing::host(
        &app.config().identifier,
        cfg!(target_os = "macos"),
        || sharing::folders(&app.state::<Environment>()),
        std::env::current_exe,
    )
}

/// The pace of the looks at a listener starting or stopping, and how long each
/// wait for it lasts.
fn waits() -> Waits<impl Fn() -> Sleep, impl Fn(Wait) -> Sleep> {
    Waits {
        look_again: || tokio::time::sleep(LOOK_AGAIN),
        deadline: |wait| {
            tokio::time::sleep(match wait {
                Wait::Stopping => TIME_TO_STOP,
                Wait::Listening => TIME_TO_LISTEN,
            })
        },
    }
}

fn mac<R: Runtime>(app: &AppHandle<R>) -> Mac {
    let environment = app.state::<Environment>();

    Mac::from_environment(|name| environment.text(name))
}

/// How sharing stands on this Mac.
///
/// # Errors
///
/// Returns why when this Trunk cannot tell where it runs from.
#[tauri::command]
pub async fn sharing_state<R: Runtime>(
    _activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<State, TrunkError> {
    let host = host(&app)?;
    Ok(read(&mac(&app), &host).await)
}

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

/// Open System Settings at Login Items, where the user turned the listener off.
///
/// # Errors
///
/// Returns why System Settings could not be opened.
#[tauri::command]
pub async fn sharing_open_login_items(
    _activity: crate::activity::Activity,
) -> Result<(), TrunkError> {
    let unopened = |why: String| {
        TrunkError::new(
            Code::SettingsNotOpened,
            format!("System Settings could not be opened: {why}"),
        )
    };
    let status = tokio::process::Command::from(trunk_git::child::command("/usr/bin/open"))
        .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
        .status()
        .await
        .map_err(|error| unopened(error.to_string()))?;
    if !status.success() {
        return Err(unopened(status.to_string()));
    }

    Ok(())
}
