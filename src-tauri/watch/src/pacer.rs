//! When a batch of the changes a watch reports goes out, and what holds it back.

use std::time::Duration;

use crate::changes::Changes;
use crate::writers::Writer;

/// How long the first change after a quiet spell waits for the writes that come
/// with it, such as an editor's rename over the file it saved.
pub(crate) const GATHER_WINDOW: Duration = Duration::from_millis(25);

/// The least time between two deliveries, which bounds the refreshes a burst of
/// writes such as a checkout or a build can cause.
pub(crate) const PACING_INTERVAL: Duration = Duration::from_millis(300);

/// How long a due batch waits for Git to release the index lock.
///
/// An operation run outside the app, such as a checkout, then shows its result
/// rather than a state halfway through it. A lock left behind by a crashed Git
/// still lets changes through after this.
pub(crate) const LOCK_PATIENCE: Duration = Duration::from_secs(1);

/// How often a batch held for one of the app's own writes checks whether the write
/// has ended. Nothing else wakes the pacer then, since the run's last writes may
/// already have been reported.
pub(crate) const APP_WRITE_RECHECK: Duration = Duration::from_millis(20);

/// What a held batch waits for once it is due.
#[derive(Clone, Copy)]
enum Wait {
    /// Nothing yet: it goes out at its due time unless someone is writing then.
    Nothing,
    /// Git has held the index lock since this time.
    IndexLock { since: Duration },
    /// The app was writing the repository, so the batch looks again at this time.
    AppWrite { look_again: Duration },
}

struct Held {
    due: Duration,
    changes: Changes,
    wait: Wait,
}

/// Releases changes in batches, at times measured from when the watch began.
///
/// The first change after a quiet spell goes out when its gather window closes,
/// and a change that follows a refresh waits until the pacing interval since that
/// refresh has passed. A change never moves the deadline already set.
#[derive(Default)]
pub(crate) struct Pacer {
    held: Option<Held>,
    delivered_at: Option<Duration>,
}

impl Pacer {
    /// Adds `changes`, seen at `now`, to the batch held for release.
    pub(crate) fn record(&mut self, now: Duration, changes: Changes) {
        if let Some(held) = &mut self.held {
            held.changes.absorb(changes);
            return;
        }

        let gathered = now + GATHER_WINDOW;
        let due = self.delivered_at.map_or(gathered, |delivered| {
            gathered.max(delivered + PACING_INTERVAL)
        });

        self.held = Some(Held {
            due,
            changes,
            wait: Wait::Nothing,
        });
    }

    /// When the held batch next needs looking at, or `None` when nothing is held.
    #[must_use]
    pub(crate) fn deadline(&self) -> Option<Duration> {
        self.held.as_ref().map(|held| match held.wait {
            Wait::Nothing => held.due,
            Wait::IndexLock { since } => since + LOCK_PATIENCE,
            Wait::AppWrite { look_again } => look_again,
        })
    }

    /// Hands the held batch to `deliver` once it is due, unless the app is writing
    /// the repository, or the index is locked and has not been for [`LOCK_PATIENCE`]
    /// yet. A batch `deliver` answers reached a view starts the pacing interval.
    pub(crate) fn release(
        &mut self,
        now: Duration,
        writer: impl FnOnce() -> Writer,
        deliver: impl FnOnce(Changes) -> bool,
    ) {
        let Some(changes) = self.take_due(now, writer) else {
            return;
        };

        if deliver(changes) {
            self.delivered_at = Some(now);
        }
    }

    fn take_due(&mut self, now: Duration, writer: impl FnOnce() -> Writer) -> Option<Changes> {
        let held = self.held.as_mut()?;
        if now < held.due {
            return None;
        }

        match writer() {
            Writer::App => {
                held.wait = Wait::AppWrite {
                    look_again: now + APP_WRITE_RECHECK,
                };
                return None;
            }
            Writer::Git => {
                let since = match held.wait {
                    Wait::IndexLock { since } => since,
                    Wait::Nothing | Wait::AppWrite { .. } => now,
                };
                if now < since + LOCK_PATIENCE {
                    held.wait = Wait::IndexLock { since };
                    return None;
                }
            }
            Writer::Nobody => {}
        }

        self.held.take().map(|held| held.changes)
    }

    #[must_use]
    pub(crate) const fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// Drops the held batch, for a refresh that covers it.
    pub(crate) fn discard(&mut self) {
        self.held = None;
    }
}

#[cfg(test)]
mod tests;
