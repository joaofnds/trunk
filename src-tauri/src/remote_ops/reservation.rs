use std::sync::Mutex;

use trunk_git::error::TrunkError;

use super::{
    Admission, RemoteOps, RemoteProcess, RemoteTarget, operation_cancelled, session_closed,
};

struct WaitingForeground<'a> {
    running: &'a Mutex<RemoteOps>,
    id: u64,
}

impl Drop for WaitingForeground<'_> {
    fn drop(&mut self) {
        self.running.lock().unwrap().stop_waiting(self.id);
    }
}

/// The owner of one reservation. An identity, rather than a path, controls cleanup.
pub struct RemoteReservation<'a> {
    running: &'a Mutex<RemoteOps>,
    id: u64,
}

impl<'a> RemoteReservation<'a> {
    /// Validate the repository session while cancellation and acquisition are excluded.
    pub(crate) fn acquire_background_checked(
        running: &'a Mutex<RemoteOps>,
        target: RemoteTarget<'_>,
        valid: impl FnOnce() -> bool,
    ) -> Result<Self, TrunkError> {
        let mut registry = running.lock().unwrap();
        if !valid() {
            return Err(session_closed());
        }

        let id = registry.reserve_background(target)?;
        drop(registry);
        Ok(Self { running, id })
    }

    /// Take the user's slot, waiting while a background fetch holds the repository,
    /// since the user asked for this operation and the fetch is only housekeeping. The fetch
    /// is not stopped for it, because a fetch or pull would download the same objects again.
    ///
    /// # Errors
    ///
    /// Returns `not_open` for a closed session, `cancelled` when the user cancels
    /// while waiting, or `op_in_progress` while another user operation runs.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub async fn acquire_foreground_when_free(
        running: &'a Mutex<RemoteOps>,
        target: RemoteTarget<'_>,
        valid: impl Fn() -> bool,
    ) -> Result<Self, TrunkError> {
        let mut place: Option<WaitingForeground<'a>> = None;
        let in_line = &mut place;
        let admitted = RemoteOps::until(running, move |registry| {
            let queued = in_line.as_ref().map(|waiting| waiting.id);
            match registry.admit_foreground(target, queued, &valid) {
                Ok(Admission::Reserved(id)) => Some(Ok(id)),
                Ok(Admission::Queued(id)) => {
                    *in_line = Some(WaitingForeground { running, id });
                    None
                }
                Ok(Admission::StillQueued) => None,
                Err(refusal) => Some(Err(refusal)),
            }
        })
        .await;

        admitted.map(|id| Self { running, id })
    }

    pub(crate) async fn until_cancelled(&self) {
        RemoteOps::until(self.running, |registry| {
            registry.is_cancelled(self.id).then_some(())
        })
        .await;
    }

    /// Attach the child only while the reservation still exists. Cancellation before
    /// spawn is remembered, so it cannot lose the newly created process.
    pub(crate) fn attach(&self, process: RemoteProcess) {
        let mut running = self.running.lock().unwrap();
        let wanted = running
            .operations
            .get_mut(&self.id)
            .is_some_and(|operation| {
                operation.process = Some(process);
                !operation.cancelled
            });
        drop(running);

        if !wanted {
            process.stop();
        }
    }

    /// Leave the process to finish what it does next. A cancellation from here on is
    /// remembered and stops nothing. Refused once the operation is cancelled.
    pub(crate) fn let_finish(&self) -> Result<(), TrunkError> {
        let mut running = self.running.lock().unwrap();
        let operation = running
            .operations
            .get_mut(&self.id)
            .filter(|operation| !operation.cancelled)
            .ok_or_else(operation_cancelled)?;
        operation.process = None;
        drop(running);

        Ok(())
    }

    #[must_use]
    pub(crate) fn cancelled(&self) -> bool {
        self.running.lock().unwrap().is_cancelled(self.id)
    }

    /// Record an observed exit while retaining exclusion for graph reconciliation.
    pub(crate) fn exited(&self) {
        if let Some(operation) = self.running.lock().unwrap().operations.get_mut(&self.id) {
            operation.process = None;
        }
    }
}

impl Drop for RemoteReservation<'_> {
    fn drop(&mut self) {
        let process = self
            .running
            .lock()
            .unwrap()
            .operations
            .get(&self.id)
            .and_then(|operation| operation.process);
        if let Some(process) = process {
            process.stop_and_wait();
        }
        self.running.lock().unwrap().complete(self.id);
    }
}
