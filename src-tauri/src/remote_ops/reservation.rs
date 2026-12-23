//! Holding a repository for one remote operation, from its start until its process has
//! ended.

use std::sync::Mutex;

use trunk_git::error::TrunkError;

use super::{Admission, RemoteOps, RemoteProcess, RemoteTarget, session_closed};

/// A user operation's place in line behind a background fetch, given up on drop.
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
    /// # Errors
    ///
    /// Returns `op_in_progress` when execution cannot be reserved.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub fn acquire_background(
        running: &'a Mutex<RemoteOps>,
        target: RemoteTarget<'_>,
    ) -> Result<Self, TrunkError> {
        let id = running.lock().unwrap().reserve_background(target)?;
        Ok(Self { running, id })
    }

    /// Validate the repository session while cancellation and acquisition are excluded.
    ///
    /// # Errors
    ///
    /// Returns `not_open` for a closed session or `op_in_progress` for a conflicting job.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub fn acquire_background_checked(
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
    /// since the user asked for this operation and the fetch is only housekeeping.
    /// The fetch is never stopped for it: killing its worker during the ref update
    /// leaves lock files behind, and marking it cancelled makes a fetch that
    /// updated the refs restore the `FETCH_HEAD` from before it.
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

    /// Resolve once the user cancels this operation or its reservation is gone, for an
    /// operation that waits on something else before it starts its process.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub async fn until_cancelled(&self) {
        RemoteOps::until(self.running, |registry| {
            registry.is_cancelled(self.id).then_some(())
        })
        .await;
    }

    /// Attach the child only while the reservation still exists. Cancellation before
    /// spawn is remembered, so it cannot lose the newly created process.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub fn attach(&self, process: RemoteProcess) {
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

    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.running.lock().unwrap().is_cancelled(self.id)
    }

    /// Record an observed exit while retaining exclusion for graph reconciliation.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub fn exited(&self) {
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
