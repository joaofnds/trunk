use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Moment(u64);

impl Moment {
    #[cfg(any(test, feature = "test-util"))]
    pub(super) const fn from_ms(ms: u64) -> Self {
        Self(ms)
    }

    pub(super) const fn as_ms(self) -> u64 {
        self.0
    }

    pub(super) fn after(self, wait: Duration) -> Self {
        Self(self.0.saturating_add(whole_ms(wait)))
    }
}

pub(super) struct Clock {
    started: Instant,
    epoch: Moment,
    #[cfg(any(test, feature = "test-util"))]
    fixed: std::sync::Mutex<Option<Moment>>,
}

impl Default for Clock {
    #[expect(clippy::disallowed_methods, reason = "this is the real clock")]
    fn default() -> Self {
        Self {
            started: Instant::now(),
            epoch: wall_time(),
            #[cfg(any(test, feature = "test-util"))]
            fixed: std::sync::Mutex::default(),
        }
    }
}

impl Clock {
    #[cfg(any(test, feature = "test-util"))]
    pub(super) fn fix(&self, now: Moment) {
        *self.fixed.lock().unwrap() = Some(now);
    }

    #[expect(clippy::disallowed_methods, reason = "this is the real clock")]
    pub(super) fn now(&self) -> Moment {
        #[cfg(any(test, feature = "test-util"))]
        {
            let fixed = *self.fixed.lock().unwrap();
            if let Some(now) = fixed {
                return now;
            }
        }
        self.epoch.after(self.started.elapsed())
    }
}

#[expect(clippy::disallowed_methods, reason = "this is the real wall clock")]
fn wall_time() -> Moment {
    Moment(whole_ms(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    ))
}

pub(super) fn whole_ms(length: Duration) -> u64 {
    u64::try_from(length.as_millis()).unwrap_or(u64::MAX)
}
