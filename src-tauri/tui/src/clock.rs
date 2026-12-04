//! The real clocks, read here and nowhere else, so everything that depends on the time
//! takes it as an argument a test can drive.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// The time since the Unix epoch by the system clock, or none when the clock is set
/// before it.
#[must_use]
#[expect(clippy::disallowed_methods, reason = "this is the real wall clock")]
pub fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// The minute `since_epoch` falls in, counted from the epoch.
#[must_use]
pub fn minute_of(since_epoch: Duration) -> i64 {
    i64::try_from(since_epoch.as_secs() / 60).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::minute_of;

    #[test]
    fn a_time_falls_in_the_minute_it_has_reached() {
        assert_eq!(minute_of(Duration::from_secs(179)), 2);
    }
}
