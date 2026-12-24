//! The real clocks and timed waits, here and nowhere else, so everything that depends on
//! the time takes it as an argument a test can drive.

use std::io;
use std::os::fd::AsFd;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

/// How long it has run since it started, by the monotonic clock.
pub struct Stopwatch(Instant);

impl Stopwatch {
    #[must_use]
    #[expect(clippy::disallowed_methods, reason = "the stopwatch is the real clock")]
    pub fn start() -> Self {
        Self(Instant::now())
    }

    #[must_use]
    #[expect(clippy::disallowed_methods, reason = "the stopwatch is the real clock")]
    pub fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

/// The time since the Unix epoch by the system clock, taken as none at all when the
/// clock is set before the epoch.
#[must_use]
#[expect(clippy::disallowed_methods, reason = "this is the real wall clock")]
pub fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// Waits up to `timeout` for the next value `receiver` takes.
///
/// # Errors
///
/// `Timeout` when none arrives in time, and `Disconnected` when every sender is gone.
#[expect(clippy::disallowed_methods, reason = "this is the real timed wait")]
pub fn receive_within<T>(receiver: &Receiver<T>, timeout: Duration) -> Result<T, RecvTimeoutError> {
    receiver.recv_timeout(timeout)
}

/// Waits up to `timeout` for `fd` to have input, and answers whether it has.
///
/// # Errors
///
/// Returns the system's error when the wait fails.
#[expect(clippy::disallowed_methods, reason = "this is the real timed wait")]
pub fn readable_within(fd: impl AsFd, timeout: Duration) -> io::Result<bool> {
    let timeout = Timespec::try_from(timeout).map_err(io::Error::other)?;
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];

    Ok(poll(&mut fds, Some(&timeout))? > 0)
}

/// A minute, counted from the epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Minute(i64);

impl Minute {
    /// The minute `since_epoch` falls in.
    #[must_use]
    pub fn of(since_epoch: Duration) -> Self {
        Self(i64::try_from(since_epoch.as_secs() / 60).unwrap_or(i64::MAX))
    }

    /// How many minutes ago `timestamp`, in seconds since the epoch, was.
    #[must_use]
    pub const fn since(self, timestamp: i64) -> i64 {
        self.0 - timestamp.div_euclid(60)
    }
}

/// How long from `since_epoch` until the next minute starts.
#[must_use]
pub const fn until_next_minute(since_epoch: Duration) -> Duration {
    let into_this_minute = Duration::new(since_epoch.as_secs() % 60, since_epoch.subsec_nanos());

    Duration::from_secs(60).saturating_sub(into_this_minute)
}

#[cfg(test)]
mod tests;
