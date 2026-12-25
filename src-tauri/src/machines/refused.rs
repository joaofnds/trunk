use serde_json::Value;
use trunk_git::error::Code;

use super::Unreached;
use super::connection::rejection;

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    Unavailable,
    Lost,
    Unreached { reason: Unreached, why: String },
}

impl Refused {
    pub(super) fn rejection(self, machine: &str) -> Value {
        match self {
            Self::Unavailable => rejection(
                Code::MachinesUnavailable,
                "Tailscale is not installed on this machine, so Trunk reaches no other machine.",
            ),
            Self::Lost => not_connected(machine),
            Self::Unreached { why, .. } => rejection(
                Code::MachineUnreachable,
                &format!("Could not connect to {machine}: {why}"),
            ),
        }
    }
}

pub(super) fn not_connected(machine: &str) -> Value {
    rejection(
        Code::MachineNotConnected,
        &format!("Not connected to {machine}."),
    )
}
