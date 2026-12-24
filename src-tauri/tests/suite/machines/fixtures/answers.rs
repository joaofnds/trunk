use serde_json::{Value, json};
use trunk_git::error::{Code, TrunkError};
use trunk_lib::machines::Answer;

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
    json!(TrunkError::new(
        Code::NotOpen,
        format!("Repository not open: {name}")
    ))
}
