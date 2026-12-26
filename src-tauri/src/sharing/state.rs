use serde::Serialize;
use ts_rs::TS;

use super::host::{Host, Places};
use super::look::look;
use super::system::System;
use crate::serve::{SERVE_PORT, TIME_FOR_SESSIONS};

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

async fn read_mac(system: &impl System, places: &Places) -> State {
    let seen = look(system, places).await;

    let kind = seen.kind();
    let stopped = if kind == Kind::OnNotAnswering {
        let reason = places.last_reason().await;
        Some(reason.unwrap_or_else(|| "the listener stopped".to_owned()))
    } else {
        None
    };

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingState")]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    pub kind: Kind,
    pub reasons: Vec<String>,
    pub port: u16,
    pub mapping: Option<String>,
    pub squatter: Option<String>,
    pub stopped: Option<String>,
    pub can_turn_on: bool,
    pub can_turn_off: bool,
    pub machine: Option<Machine>,
    pub cut_after_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingKind")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    OtherSystem,
    Unavailable,
    BlockedByMapping,
    BlockedBySquatter,
    TurnedOffInLoginItems,
    Off,
    On,
    OnNotAnswering,
    PartlyOn,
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
