use std::time::{Duration, Instant};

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

    /// `None` once the instance should quit.
    pub(crate) fn remaining(&self, now: Instant) -> Option<Duration> {
        let left = (self.last + self.limit).saturating_duration_since(now);
        (!left.is_zero()).then_some(left)
    }
}

#[cfg(test)]
mod tests;
