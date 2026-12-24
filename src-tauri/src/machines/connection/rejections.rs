use crate::serve::wire::RefusalCode;
use serde_json::{Value, json};
use trunk_git::error::{Code, TrunkError};

/// What a request is rejected with when its server answers a command with bytes,
/// an asset with a value, or with markup that holds anything but text.
pub(super) fn mismatch() -> Value {
    rejection(
        Code::MachineMisanswered,
        "The other machine answered something else than it was asked.",
    )
}

/// What a request is rejected with when its server turned it away.
pub(super) fn refused(reason: RefusalCode) -> Value {
    let message = match reason {
        RefusalCode::UnknownCommand => {
            "The other machine does not know this command, so it did not run."
        }
        RefusalCode::Busy => {
            "The other machine is busy with other commands, so this one did not run. Try again in a moment."
        }
        RefusalCode::Ending => {
            "Trunk is shutting down on the other machine, so the command did not run."
        }
        RefusalCode::Malformed => {
            "The other machine could not read the command, so it did not run."
        }
        RefusalCode::Oversized => {
            "The command is larger than the other machine accepts, so it did not run."
        }
        RefusalCode::Unavailable => {
            "Trunk could not start on the other machine, so the command did not run."
        }
        RefusalCode::Panicked => {
            return rejection(
                Code::MachineStoppedPartway,
                "The command stopped partway on the other machine and may have changed something. Check before you run it again.",
            );
        }
    };

    rejection(Code::MachineRefused, message)
}

/// A failure of this Trunk's own, in the shape a command rejects with.
pub(crate) fn rejection(code: Code, message: &str) -> Value {
    json!(TrunkError::new(code, message))
}
