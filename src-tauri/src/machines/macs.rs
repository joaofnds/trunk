use ts_rs::TS;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::Machines;
use crate::tailscale::{Mac, NoStatus, Status};

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Macs {
    NoTailscale,
    Off {
        why: String,
    },
    /// This Mac is tagged in Tailscale, so it belongs to no login and no Mac is its own.
    Tagged,
    NoMagicDns,
    Listed {
        macs: Vec<Mac>,
        https: bool,
    },
}

impl Macs {
    #[must_use]
    pub(crate) fn of(status: Option<Result<Status, NoStatus>>) -> Self {
        match status {
            None => Self::NoTailscale,
            Some(Err(failure)) => Self::Off {
                why: failure.to_string(),
            },
            Some(Ok(status)) if status.login.is_none() => Self::Tagged,
            Some(Ok(status)) if !status.magic_dns => Self::NoMagicDns,
            Some(Ok(status)) => Self::Listed {
                macs: status.macs,
                https: status.https,
            },
        }
    }
}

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

#[cfg(test)]
mod tests;
