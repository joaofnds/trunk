//! What Trunk is doing right now, so an update waits for it and nothing new starts while
//! one is being installed.

mod admission;
mod error;
mod invoke;
mod lease;
mod parking;
mod preparation;
#[cfg(test)]
mod test_requests;

pub(crate) use error::ActivityError;
pub use lease::Activity;
pub(crate) use preparation::UpdatePermit;

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use admission::{Admission, Phase, Request};
use tokio::sync::Notify;

#[derive(Debug, Clone, Default)]
pub struct ActivityState(Arc<Gate>);

#[derive(Debug, Default)]
struct Gate {
    admission: Mutex<Admission>,
    changed: Condvar,
    tab_saves_finished: Notify,
}

impl ActivityState {
    /// Admit ordinary work while no update is being prepared.
    ///
    /// # Errors
    ///
    /// Returns busy once update preparation has begun.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub fn acquire(&self) -> Result<Activity, ActivityError> {
        self.admit(&Request::OwnWork)
    }

    /// Admit the write of a setting picked from the native menu, which reaches the disk
    /// even when Trunk quits.
    pub(crate) fn acquire_menu_save(&self) -> Result<Activity, ActivityError> {
        self.admit(&Request::MenuSave)
    }

    fn admit(&self, request: &Request<'_>) -> Result<Activity, ActivityError> {
        let mut admission = self.lock();
        if !admission.admits(request) {
            return Err(ActivityError::busy());
        }

        let save = request.save();
        admission.enter(save);
        drop(admission);

        Ok(Activity::holding(self.clone(), save))
    }

    /// Accept a quit, unless an update is already past waiting for work to settle.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    #[must_use]
    pub(crate) fn begin_exit(&self) -> bool {
        let mut admission = self.lock();
        if matches!(admission.phase, Phase::Preparing(_) | Phase::Installing(_)) {
            return false;
        }

        admission.phase = Phase::Exiting;
        drop(admission);
        self.0.changed.notify_all();

        true
    }

    /// Finish the settings writes already admitted before the desktop runtime exits.
    pub(crate) fn finish_saves_at_exit(&self) {
        self.lock().phase = Phase::Exiting;
        self.0.changed.notify_all();

        drop(self.wait_while(Admission::is_saving));
    }

    /// Wait before taking a blocking worker to read the tab preferences.
    pub(crate) async fn wait_for_tab_saves(&self) {
        loop {
            // notify_waiters also reaches futures created before their first poll.
            let finished = self.0.tab_saves_finished.notified();
            if !self.lock().is_saving_tabs() {
                return;
            }

            finished.await;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Admission> {
        self.0.admission.lock().unwrap()
    }
}

#[cfg(test)]
mod tests;
