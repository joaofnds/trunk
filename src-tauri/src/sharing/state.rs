use serde::Serialize;
use ts_rs::TS;

use super::host::{Host, Places};
use super::kind::Kind;
use super::look::look;
use super::system::System;
use crate::serve::TIME_FOR_SESSIONS;

pub(crate) async fn read(system: &impl System, host: &Host) -> State {
    match host {
        Host::Mac(places) => read_mac(system, places).await,
        Host::OtherSystem => State::of(Kind::OtherSystem, None),
    }
}

async fn read_mac(system: &impl System, places: &Places) -> State {
    let mut seen = look(system, places).await;
    let can_turn_off = seen.any_piece();
    let machine = Machine::named(seen.tailnet_name.take(), || system.host_name());

    State {
        can_turn_off,
        ..State::of(seen.kind(places).await, machine)
    }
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
    fn of(sharing: Kind, machine: Option<Machine>) -> Self {
        Self {
            can_turn_on: sharing.refusal().is_none(),
            can_turn_off: false,
            sharing,
            machine,
            cut_after_seconds: TIME_FOR_SESSIONS.as_secs(),
        }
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
