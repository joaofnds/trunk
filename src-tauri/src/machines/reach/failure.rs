use std::io;
use ts_rs::TS;

/// What kept a machine from being reached, as the window tells one case from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Unreached {
    /// Nothing listens where Serve would, so Trunk there is not sharing.
    NotSharing,
    /// The try was given up before the machine answered: asleep, or a firewall
    /// drops the connection.
    NoAnswer,
    /// It runs another version of Trunk than this one.
    OtherVersion,
    /// It serves as many windows as it can.
    Full,
    /// It cannot take a connection right now.
    Busy,
    /// Sharing is set up there, but nothing listens behind it.
    NotServing,
    /// Its listener cannot read what admits a window, so sharing there needs turning
    /// off and on again.
    BrokenSharing,
    /// Any other reason, which its words say.
    Other,
}

/// What kept a machine from being reached in `failure`.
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

/// Whether `failure` to reach a machine stays until something changes on this
/// machine, in Tailscale, or on the machine itself, so a later try alone does not
/// mend it.
pub(crate) fn needs_a_change(failure: &io::Error) -> bool {
    let Some(inner) = failure.get_ref() else {
        return false;
    };

    inner.is::<NeedsAChange>()
}

/// A failure to reach a machine, in words a user is shown, that a later try alone
/// does not mend.
#[derive(Debug)]
struct NeedsAChange(String, Unreached);

impl std::fmt::Display for NeedsAChange {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for NeedsAChange {}

/// A failure to reach a machine, in words a user is shown, that a later try may
/// mend, for a reason the window tells apart.
#[derive(Debug)]
struct Passing(String, Unreached);

impl std::fmt::Display for Passing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Passing {}

/// A failure to reach a machine that a later try may mend.
pub(super) fn could_not_be_reached() -> io::Error {
    passing("it could not be reached")
}

/// A failure to reach a machine, in words a user is shown, that a later try may
/// mend.
pub(super) fn passing(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why)
}

/// A failure to reach a machine for `reason`, in words a user is shown, that a later
/// try may mend.
pub(super) fn passing_as(why: &str, reason: Unreached) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, Passing(why.into(), reason))
}

/// A failure to reach a machine, in words a user is shown, that a later try alone
/// does not mend.
pub(in crate::machines) fn needing_a_change(why: &str) -> io::Error {
    needing_a_change_as(why, Unreached::Other)
}

/// A failure to reach a machine for `reason`, in words a user is shown, that a later
/// try alone does not mend.
pub(in crate::machines) fn needing_a_change_as(why: &str, reason: Unreached) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotConnected,
        NeedsAChange(why.into(), reason),
    )
}
