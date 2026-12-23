use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::thread::ThreadId;

use super::Ticker;

/// A ticker a test drives by hand through its [`PollDriver`].
///
/// The loop waits here between cycles, where dropping its handle cannot reach it. Dropping
/// the driver ends it instead.
pub struct ManualTicker {
    ticks: Receiver<()>,
    done: SyncSender<()>,
    baseline_thread: Arc<OnceLock<ThreadId>>,
}

/// The test's end of a [`ManualTicker`]. Dropping it ends the poll loop.
pub struct PollDriver {
    ticks: SyncSender<()>,
    done: Receiver<()>,
    baseline_thread: Arc<OnceLock<ThreadId>>,
}

impl ManualTicker {
    #[must_use]
    pub fn new() -> (Self, PollDriver) {
        let (tick, ticks) = sync_channel(0);
        let (cycle_done, done) = sync_channel(0);
        let baseline_thread = Arc::new(OnceLock::new());

        (
            Self {
                ticks,
                done: cycle_done,
                baseline_thread: Arc::clone(&baseline_thread),
            },
            PollDriver {
                ticks: tick,
                done,
                baseline_thread,
            },
        )
    }
}

impl Ticker for ManualTicker {
    fn wait(&self) -> bool {
        self.ticks.recv().is_ok()
    }

    fn baseline_read(&self) {
        let _ = self.baseline_thread.set(std::thread::current().id());
    }

    fn cycle_done(&self) {
        let _ = self.done.send(());
    }
}

impl PollDriver {
    /// Runs one poll cycle and returns once it has finished, so what the cycle was going to
    /// do has already happened. `false` means the loop ended instead of finishing it.
    #[must_use]
    pub fn run_cycle(&self) -> bool {
        self.ticks.send(()).is_ok() && self.done.recv().is_ok()
    }

    /// The thread the baseline was read on, or `None` before it was read.
    #[must_use]
    pub fn baseline_thread(&self) -> Option<ThreadId> {
        self.baseline_thread.get().copied()
    }
}
