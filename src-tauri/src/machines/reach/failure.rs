use std::io;
use ts_rs::TS;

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

#[must_use]
pub(crate) fn unreached(failure: &io::Error) -> Unreached {
    if failure.kind() == io::ErrorKind::TimedOut {
        return Unreached::NoAnswer;
    }

    let inner = failure.get_ref();
    if let Some(NeedsAChange(_, reason)) = inner.and_then(|inner| inner.downcast_ref()) {
        return *reason;
    }

    if let Some(Passing(_, reason)) = inner.and_then(|inner| inner.downcast_ref()) {
        return *reason;
    }

    Unreached::Other
}

pub(crate) fn needs_a_change(failure: &io::Error) -> bool {
    let Some(inner) = failure.get_ref() else {
        return false;
    };

    inner.is::<NeedsAChange>()
}

#[derive(Debug)]
struct NeedsAChange(String, Unreached);

impl std::fmt::Display for NeedsAChange {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for NeedsAChange {}

#[derive(Debug)]
struct Passing(String, Unreached);

impl std::fmt::Display for Passing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Passing {}

pub(super) fn could_not_be_reached() -> io::Error {
    passing("it could not be reached")
}

pub(super) fn passing(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why)
}

pub(super) fn passing_as(why: &str, reason: Unreached) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, Passing(why.into(), reason))
}

pub(in crate::machines) fn needing_a_change(why: &str) -> io::Error {
    needing_a_change_as(why, Unreached::Other)
}

pub(in crate::machines) fn needing_a_change_as(why: &str, reason: Unreached) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotConnected,
        NeedsAChange(why.into(), reason),
    )
}
