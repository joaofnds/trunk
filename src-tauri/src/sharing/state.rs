//! How sharing stands on this Mac, and everything the Sharing section shows of it.

use serde::Serialize;
use ts_rs::TS;

use super::host::{Host, Places};
use super::look::look;
use super::system::System;
use crate::serve::{SERVE_PORT, TIME_FOR_SESSIONS, last_exit};

/// Read how sharing stands on `host`, whose pieces `system` reads.
pub(crate) async fn read(system: &impl System, host: &Host) -> State {
    match host {
        Host::Mac(places) => read_mac(system, places).await,
        Host::OtherSystem => State {
            kind: Kind::OtherSystem,
            reasons: Vec::new(),
            port: SERVE_PORT,
            mapping: None,
            squatter: None,
            stopped: None,
            can_turn_on: false,
            can_turn_off: false,
            machine: None,
            cut_after_seconds: TIME_FOR_SESSIONS.as_secs(),
        },
    }
}

/// Read how sharing stands on the Mac `system` reads, with its files at `places`.
async fn read_mac(system: &impl System, places: &Places) -> State {
    let seen = look(system, places).await;

    let kind = seen.kind();
    let stopped = (kind == Kind::OnNotAnswering).then(|| {
        last_exit::read(&places.last_exit).unwrap_or_else(|| "the listener stopped".to_owned())
    });

    State {
        kind,
        can_turn_on: matches!(kind, Kind::Off | Kind::OnNotAnswering | Kind::PartlyOn),
        can_turn_off: seen.pieces().iter().any(|piece| *piece),
        reasons: seen.reasons,
        port: SERVE_PORT,
        mapping: seen.mapping.filter(|_| kind == Kind::BlockedByMapping),
        squatter: seen.squatter.filter(|_| kind == Kind::BlockedBySquatter),
        stopped,
        machine: Machine::named(seen.tailnet_name, || system.host_name()),
        cut_after_seconds: TIME_FOR_SESSIONS.as_secs(),
    }
}

/// How sharing stands, with everything the Sharing section shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingState")]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    pub kind: Kind,
    /// Why this Mac cannot share, one for each cause.
    pub reasons: Vec<String>,
    /// The port other Macs reach this one at.
    pub port: u16,
    /// What the port maps to, when that blocks sharing.
    pub mapping: Option<String>,
    /// What holds the listener's port, when it blocks sharing.
    pub squatter: Option<String>,
    /// Why the listener stopped, when sharing is on and nothing answers.
    pub stopped: Option<String>,
    pub can_turn_on: bool,
    pub can_turn_off: bool,
    /// This Mac, on a Mac that Tailscale or its network names.
    pub machine: Option<Machine>,
    /// How long a push still running when sharing turns off has before it is cut.
    pub cut_after_seconds: u64,
}

/// How sharing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingKind")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    /// Trunk runs on a system other than macOS, where sharing is not built.
    OtherSystem,
    /// This Mac cannot share, for every reason listed.
    Unavailable,
    /// The sharing port maps to something other than Trunk's listener.
    BlockedByMapping,
    /// Something other than Trunk's listener holds the listener's port.
    BlockedBySquatter,
    /// The user turned the listener off in Login Items.
    TurnedOffInLoginItems,
    Off,
    On,
    /// The plist and the mapping are there, and no Trunk listener answers.
    OnNotAnswering,
    /// Some of the plist, the job, the listener and the mapping are there.
    PartlyOn,
}

/// This Mac, as the Sharing section names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingMachine")]
#[serde(rename_all = "camelCase")]
pub(crate) struct Machine {
    /// The first label of its name on the tailnet, or its host name off a tailnet.
    pub name: String,
}

impl Machine {
    /// This Mac as `tailnet_name` names it, or as `host_name` does when Tailscale
    /// gives no name, or nothing when neither names it.
    fn named(
        tailnet_name: Option<String>,
        host_name: impl FnOnce() -> Option<String>,
    ) -> Option<Self> {
        let name = tailnet_name
            .as_deref()
            .map(crate::tailscale::short_name)
            .filter(|label| !label.is_empty())
            .or_else(host_name)
            .filter(|name| !name.is_empty())?;

        Some(Self { name })
    }
}

#[cfg(test)]
mod tests;
