use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub(super) struct Clock {
    started: Instant,
    epoch: u64,
    #[cfg(any(test, feature = "test-util"))]
    fixed: std::sync::Mutex<Option<u64>>,
}

impl Default for Clock {
    #[expect(clippy::disallowed_methods, reason = "this is the real clock")]
    fn default() -> Self {
        Self {
            started: Instant::now(),
            epoch: now_ms(),
            #[cfg(any(test, feature = "test-util"))]
            fixed: std::sync::Mutex::default(),
        }
    }
}

impl Clock {
    #[cfg(any(test, feature = "test-util"))]
    pub(super) fn fix(&self, now: u64) {
        *self.fixed.lock().unwrap() = Some(now);
    }

    #[expect(clippy::disallowed_methods, reason = "this is the real clock")]
    pub(super) fn now(&self) -> u64 {
        #[cfg(any(test, feature = "test-util"))]
        {
            let fixed = *self.fixed.lock().unwrap();
            if let Some(now) = fixed {
                return now;
            }
        }
        self.epoch
            .saturating_add(u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX))
    }
}

#[expect(clippy::disallowed_methods, reason = "this is the real wall clock")]
fn now_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}
