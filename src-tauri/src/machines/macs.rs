//! The user's other Macs, as the window lists them to open a repository on one.

use std::io;
use ts_rs::TS;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::Machines;
use crate::tailscale::{Mac, Status};

/// The user's other Macs, or why this Mac lists none.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Macs {
    /// No Tailscale client is installed here.
    NoTailscale,
    /// Tailscale here is not connected, or could not say how it stands, in its words.
    Off { why: String },
    /// This Mac is tagged in Tailscale, so it belongs to no login and no Mac is its own.
    Tagged,
    /// The tailnet does not name its machines through `MagicDNS`, so no Mac can be
    /// reached by name.
    NoMagicDns,
    /// The other Macs signed in with this Mac's login, and whether the tailnet lets
    /// this Mac have HTTPS certificates, which no Mac can share without.
    Listed { macs: Vec<Mac>, https: bool },
}

impl Macs {
    /// What this Mac lists from the `status` its Tailscale client gave, `None` when
    /// it has no client.
    #[must_use]
    pub(crate) fn of(status: Option<io::Result<Status>>) -> Self {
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

/// The user's other Macs, as Tailscale on this Mac sees them, or why it lists none.
///
/// # Errors
///
/// Never; the reasons it lists none are answers.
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
