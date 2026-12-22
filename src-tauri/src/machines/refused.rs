use serde_json::Value;
use trunk_git::error::Code;

use super::Unreached;
use super::connection::rejection;

/// Why a request was not sent to its machine.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// This Trunk has no Tailscale client, so it reaches no machine.
    Unavailable,
    /// The window was told the machine is not connected, and only a reconnect tries
    /// it again.
    Lost,
    /// It could not be reached, for `reason`, which `why` says in words a user is
    /// shown.
    Unreached { reason: Unreached, why: String },
}

impl Refused {
    /// What a command is rejected with for this, for `machine`.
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

/// What a command for `machine` is rejected with while it is not connected. It is
/// rejected where it is made, so it waits for no connection.
pub(super) fn not_connected(machine: &str) -> Value {
    rejection(
        Code::MachineNotConnected,
        &format!("Not connected to {machine}."),
    )
}
