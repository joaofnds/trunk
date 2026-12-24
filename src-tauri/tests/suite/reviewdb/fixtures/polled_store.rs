use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread::ThreadId;

use trunk_review::reviewdb::poll::{ManualTicker, PollDriver, PollHandle, spawn_ticked};

/// A poll of the store under a directory, which runs a cycle only when told to.
pub(crate) struct PolledStore {
    announcements: Receiver<()>,
    driver: PollDriver,
    _poll: PollHandle,
}

impl PolledStore {
    pub(crate) fn under(data_dir: &Path) -> Self {
        let (announce, announcements) = channel();
        let (ticker, driver) = ManualTicker::new();
        let poll = spawn_ticked(data_dir, ticker, move || announce.send(()).unwrap());

        Self {
            announcements,
            driver,
            _poll: poll,
        }
    }

    /// Run one cycle, and return how many changes it announced.
    pub(crate) fn changes_after_a_cycle(&self) -> usize {
        assert!(self.driver.run_cycle(), "the poll has ended");

        self.announcements.try_iter().count()
    }

    pub(crate) fn baseline_thread(&self) -> Option<ThreadId> {
        self.driver.baseline_thread()
    }
}
