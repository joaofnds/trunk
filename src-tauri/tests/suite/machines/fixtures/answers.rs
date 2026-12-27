use serde_json::{Value, json};
use trunk_git::error::{Code, TrunkError};
use trunk_lib::machines::Answer;
use trunk_lib::repo_path::RepoPath;

pub(crate) fn connection_ended() -> Answer {
    Err(json!(TrunkError::new(
        Code::ConnectionEnded,
        "The connection to delta ended before it answered.",
    )))
}

pub(crate) fn machine_not_connected() -> Answer {
    Err(json!(TrunkError::new(
        Code::MachineNotConnected,
        "Not connected to delta."
    )))
}

pub(crate) fn machine_unreachable(why: &str) -> Answer {
    Err(json!(TrunkError::new(
        Code::MachineUnreachable,
        format!("Could not connect to delta: {why}"),
    )))
}

pub(crate) fn not_open(name: &str) -> Value {
    json!(RepoPath::from(name).not_open())
}
