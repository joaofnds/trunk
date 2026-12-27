use std::time::Duration;

use crate::batch::{Batch, Filter};
use crate::changes::Changes;
use crate::pacer::Pacer;
use crate::writers::Writers;

/// Times are how long the watch has run.
pub(crate) struct Follower {
    filter: Filter,
    writers: Writers,
    pacer: Pacer,
}

impl Follower {
    pub(crate) fn new(filter: Filter, writers: Writers) -> Self {
        Self {
            filter,
            writers,
            pacer: Pacer::default(),
        }
    }

    pub(crate) fn record(&mut self, now: Duration, changes: Changes) {
        self.pacer.record(now, changes);
    }

    pub(crate) fn catch_up(&mut self, now: Duration) {
        self.pacer.record(now, Changes::Unscoped);
    }

    /// `receipt` is told whether there were any changes, and answers whether the refresh
    /// still waited to hear. They stay when it did not.
    pub(crate) fn cover_pending(&mut self, receipt: impl FnOnce(bool) -> bool) {
        if receipt(self.pacer.holds()) {
            self.pacer.discard();
        }
    }

    pub(crate) fn deadline(&self) -> Option<Duration> {
        self.pacer.deadline()
    }

    #[cfg(feature = "test-util")]
    pub(crate) fn batch_of(&mut self, changes: Changes) -> Option<Batch> {
        self.filter.batch_of(changes)
    }

    pub(crate) fn take_due(&mut self, now: Duration) -> Option<Batch> {
        let mut batch = None;

        self.pacer.release(
            now,
            || self.writers.current(),
            |changes| {
                batch = self.filter.batch_of(changes);
                batch.is_some()
            },
        );

        batch
    }
}

#[cfg(test)]
mod tests;
