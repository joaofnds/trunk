//! How long a process that answers requests waits for the next one before it quits.

use std::time::{Duration, Instant};

/// When the instance last heard a request, and so how long it has left.
pub(crate) struct Idle {
    limit: Duration,
    last: Instant,
}

impl Idle {
    pub(crate) const fn new(limit: Duration, launched: Instant) -> Self {
        Self {
            limit,
            last: launched,
        }
    }

    pub(crate) fn heard(&mut self, at: Instant) {
        self.last = self.last.max(at);
    }

    /// The wait left before the instance quits, or `None` once it should.
    pub(crate) fn remaining(&self, now: Instant) -> Option<Duration> {
        let left = (self.last + self.limit).saturating_duration_since(now);
        (!left.is_zero()).then_some(left)
    }
}

#[cfg(test)]
mod tests;
