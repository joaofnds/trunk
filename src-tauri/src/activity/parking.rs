//! Blocking until admission changes, and letting a test see that a waiter is blocked.

use std::sync::MutexGuard;

use super::ActivityState;
use super::admission::Admission;

impl ActivityState {
    pub(super) fn wait_while(
        &self,
        unsettled: impl Fn(&Admission) -> bool,
    ) -> MutexGuard<'_, Admission> {
        let settled = self
            .0
            .changed
            .wait_while(self.park(), |admission| unsettled(admission))
            .unwrap();

        Self::unpark(settled)
    }

    /// Block until a waiter is parked on the gate, so a test can end what it waits for
    /// knowing the wake, not the first check, is what the waiter observes.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub fn wait_until_parked(&self) {
        let admission = self.lock();
        drop(
            self.0
                .changed
                .wait_while(admission, |admission| admission.parked == 0)
                .unwrap(),
        );
    }

    #[cfg(any(test, feature = "test-util"))]
    fn park(&self) -> MutexGuard<'_, Admission> {
        let mut admission = self.lock();
        admission.parked += 1;
        self.0.changed.notify_all();

        admission
    }

    #[cfg(not(any(test, feature = "test-util")))]
    fn park(&self) -> MutexGuard<'_, Admission> {
        self.lock()
    }

    #[cfg(any(test, feature = "test-util"))]
    fn unpark(mut admission: MutexGuard<'_, Admission>) -> MutexGuard<'_, Admission> {
        admission.parked -= 1;

        admission
    }

    #[cfg(not(any(test, feature = "test-util")))]
    const fn unpark(admission: MutexGuard<'_, Admission>) -> MutexGuard<'_, Admission> {
        admission
    }
}
