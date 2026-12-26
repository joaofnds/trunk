use serde::Serialize;
use ts_rs::TS;

use super::host::{Host, Places};
use super::look::look;
use super::system::System;
use crate::serve::TIME_FOR_SESSIONS;

pub(super) const ONLY_ON_MACOS: &str = "sharing is available on macOS";

pub(crate) async fn read(system: &impl System, host: &Host) -> State {
    match host {
        Host::Mac(places) => read_mac(system, places).await,
        Host::OtherSystem => State::of(Kind::OtherSystem, false, None),
    }
}

async fn read_mac(system: &impl System, places: &Places) -> State {
    let mut seen = look(system, places).await;
    let can_turn_off = seen.any_piece();
    let machine = Machine::named(seen.tailnet_name.take(), || system.host_name());

    State::of(seen.kind(places).await, can_turn_off, machine)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingState")]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    pub sharing: Kind,
    pub can_turn_on: bool,
    pub can_turn_off: bool,
    pub machine: Option<Machine>,
    pub cut_after_seconds: u64,
}

impl State {
    fn of(sharing: Kind, can_turn_off: bool, machine: Option<Machine>) -> Self {
        Self {
            can_turn_on: sharing.refusal().is_none(),
            can_turn_off,
            sharing,
            machine,
            cut_after_seconds: TIME_FOR_SESSIONS.as_secs(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingKind")]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Kind {
    OtherSystem,
    Unavailable { reasons: Vec<String> },
    BlockedByMapping { port: u16, mapping: String },
    BlockedBySquatter { squatter: String },
    TurnedOffInLoginItems,
    Off,
    On,
    OnNotAnswering { stopped: String },
    PartlyOn,
}

impl Kind {
    /// Why sharing cannot be turned on from here.
    pub(super) fn refusal(&self) -> Option<String> {
        let why = match self {
            Self::Off | Self::OnNotAnswering { .. } | Self::PartlyOn => return None,
            Self::Unavailable { reasons } => return Some(reasons.join(", ")),
            Self::OtherSystem => ONLY_ON_MACOS,
            Self::BlockedByMapping { .. } => "the sharing port is mapped to something else",
            Self::BlockedBySquatter { .. } => "something else holds the listener's port",
            Self::TurnedOffInLoginItems => "it is turned off in Login Items",
            Self::On => "it is on",
        };

        Some(why.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingMachine")]
#[serde(rename_all = "camelCase")]
pub(crate) struct Machine {
    pub name: String,
}

impl Machine {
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
