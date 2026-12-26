use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use crate::machines::{Machines, Macs};

#[tauri::command]
pub(crate) async fn list_macs<R: Runtime>(
    _activity: crate::activity::Activity,
    app: AppHandle<R>,
) -> Result<Macs, TrunkError> {
    let tailscale = app.state::<Machines>().tailscale();
    let status = match tailscale {
        Some(tailscale) => Some(tailscale.status().await),
        None => None,
    };

    Ok(Macs::of(status))
}
