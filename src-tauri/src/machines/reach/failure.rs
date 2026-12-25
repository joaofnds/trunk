use std::io;

use ts_rs::TS;

use crate::tailscale::NoStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Unreached {
    NotSharing,
    NoAnswer,
    OtherVersion,
    Full,
    Busy,
    NotServing,
    BrokenSharing,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::machines) struct Failure {
    pub why: String,
    pub reason: Unreached,
    /// Another try fails too until someone changes something on either machine.
    pub needs_a_change: bool,
}

impl Failure {
    pub(in crate::machines) fn passing(why: impl Into<String>, reason: Unreached) -> Self {
        Self {
            why: why.into(),
            reason,
            needs_a_change: false,
        }
    }

    pub(in crate::machines) fn needing_a_change(why: impl Into<String>, reason: Unreached) -> Self {
        Self {
            why: why.into(),
            reason,
            needs_a_change: true,
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::passing(error.to_string(), Unreached::Other)
    }
}

impl From<NoStatus> for Failure {
    fn from(no_status: NoStatus) -> Self {
        let why = no_status.to_string();

        if no_status.may_pass() {
            Self::passing(why, Unreached::Other)
        } else {
            Self::needing_a_change(why, Unreached::Other)
        }
    }
}

#[cfg(test)]
mod tests;
