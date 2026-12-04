//! The Sharing section's commands: how sharing stands on this Mac, and turning it
//! on and off.

use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tokio::time::Sleep;

use crate::serve::secret::Secret;
use crate::sharing::agent::TIME_TO_STOP;
use crate::sharing::mac::Mac;
use crate::sharing::state::{self, Places, State, TurnedOff, Wait, Waits};

/// How long a listener launchd started is given to answer. It binds its port in
/// milliseconds, once dscl has listed the accounts.
const TIME_TO_LISTEN: Duration = Duration::from_secs(10);

/// How often a step that waits on the listener looks again.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

fn places<R: Runtime>(app: &AppHandle<R>) -> Result<Places, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let home = crate::sharing::home().ok_or_else(|| {
        "Trunk cannot tell this account's home folder, as HOME is not set".to_owned()
    })?;

    Ok(crate::sharing::places(
        &app.config().identifier,
        program,
        &home,
    ))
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

fn mac() -> Mac {
    Mac::from_environment(|name| std::env::var(name).ok())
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
) -> Result<State, String> {
    let places = places(&app)?;
    Ok(state::read(&mac(), &places).await)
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
) -> Result<State, String> {
    let places = places(&app)?;
    let secret = Secret::fresh()
        .map_err(|error| format!("A secret for the listener could not be made: {error}"))?;
    state::one_at_a_time(async { state::turn_on(&mac(), &places, &secret, &waits()).await }).await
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
) -> Result<TurnedOff, String> {
    let places = places(&app)?;
    Ok(state::one_at_a_time(async { state::turn_off(&mac(), &places, &waits()).await }).await)
}

/// Open System Settings at Login Items, where the user turned the listener off.
///
/// # Errors
///
/// Returns why System Settings could not be opened.
#[tauri::command]
pub async fn sharing_open_login_items(_activity: crate::activity::Activity) -> Result<(), String> {
    tokio::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
        .status()
        .await
        .map_err(|error| format!("System Settings could not be opened: {error}"))
        .and_then(|status| {
            status
                .success()
                .then_some(())
                .ok_or_else(|| format!("System Settings could not be opened: {status}"))
        })
}
