//! Which batches a watch hands on, and when.

use std::time::Duration;

use crate::batch::{Batch, Filter};
use crate::changes::Changes;
use crate::pacer::Pacer;
use crate::writers::Writers;

/// A watch's state between the changes the file system reports. Times are how long the
/// watch has run.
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

    /// Holds an unscoped change, for whatever changed while nothing was recorded.
    pub(crate) fn catch_up(&mut self, now: Duration) {
        self.pacer.record(now, Changes::Unscoped);
    }

    /// Drops the changes held, for a refresh that is about to read them. `receipt` is told
    /// whether there were any, and answers whether the refresh still waited to hear. The
    /// changes stay when it did not.
    pub(crate) fn cover_pending(&mut self, receipt: impl FnOnce(bool) -> bool) {
        if receipt(self.pacer.holds()) {
            self.pacer.discard();
        }
    }

    /// When the held changes next need looking at, or `None` when nothing is held.
    pub(crate) fn deadline(&self) -> Option<Duration> {
        self.pacer.deadline()
    }

    /// Takes the batch that is due at `now`. One that shows nothing is dropped, and does
    /// not pace the next.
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
