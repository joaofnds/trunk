//! The Sharing section's commands: how sharing stands on this Mac, and turning it
//! on and off.

use std::path::PathBuf;
use std::time::Duration;

use tauri::{AppHandle, Runtime};

use crate::serve::secret::Secret;
use crate::sharing::mac::Mac;
use crate::sharing::state::{self, Places, State, TurnedOff};

/// How long a listener launchd started is given to answer. It binds its port in
/// milliseconds, once dscl has listed the accounts.
const TIME_TO_LISTEN: Duration = Duration::from_secs(10);

/// How long `tailscale serve` is given to map the port, which it does from the
/// daemon beside it.
const TIME_TO_MAP: Duration = Duration::from_secs(10);

/// How long a listener told to stop is given to end its sessions. launchd kills it
/// after its plist's thirty seconds, so this waits a little longer.
const TIME_TO_STOP: Duration = Duration::from_secs(35);

fn places<R: Runtime>(app: &AppHandle<R>) -> Result<Places, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let home = std::env::var_os("HOME").map_or_else(PathBuf::new, PathBuf::from);

    Ok(crate::sharing::places(
        &app.config().identifier,
        program,
        &home,
    ))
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
    state::turn_on(
        &mac(),
        &places,
        &secret,
        tokio::time::sleep(TIME_TO_LISTEN),
        tokio::time::sleep(TIME_TO_MAP),
    )
    .await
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
    Ok(state::turn_off(&mac(), &places, tokio::time::sleep(TIME_TO_STOP)).await)
}

/// Open System Settings at Login Items, where the user turned the listener off.
///
/// # Errors
///
/// Returns why System Settings could not be opened.
#[tauri::command]
pub fn sharing_open_login_items(_activity: crate::activity::Activity) -> Result<(), String> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
        .status()
        .map_err(|error| format!("System Settings could not be opened: {error}"))
        .and_then(|status| {
            status
                .success()
                .then_some(())
                .ok_or_else(|| format!("System Settings could not be opened: {status}"))
        })
}
