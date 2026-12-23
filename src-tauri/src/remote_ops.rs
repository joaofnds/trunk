//! Which remote operations run, so two never write one repository's refs at once.

mod process;
mod reconciliation;
mod reservation;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;
use trunk_git::error::{Code, TrunkError};

pub use process::RemoteProcess;
pub use reconciliation::wait_background_idle;
pub use reservation::RemoteReservation;

#[derive(Debug)]
struct Operation {
    path: String,
    common: String,
    kind: OperationKind,
    process: Option<RemoteProcess>,
    cancelled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OperationKind {
    Background,
    Foreground,
}

#[derive(Clone, Copy)]
pub struct RemoteTarget<'a> {
    pub path: &'a str,
    pub common: &'a str,
}

/// A user operation waiting for a background fetch on its repository to end.
#[derive(Debug)]
struct Waiter {
    path: String,
    common: String,
    cancelled: bool,
}

/// Atomic reservations, held through process exit and graph reconciliation.
#[derive(Debug, Default)]
pub struct RemoteOps {
    operations: HashMap<u64, Operation>,
    waiters: HashMap<u64, Waiter>,
    ref_reconciliations: HashMap<String, usize>,
    sequence: u64,
    changed: Arc<Notify>,
}

impl RemoteOps {
    #[must_use]
    pub fn busy(&self, path: &str) -> bool {
        self.operations
            .values()
            .any(|operation| operation.path == path || operation.common == path)
    }

    /// # Errors
    ///
    /// Returns `op_in_progress` for a shared-repository conflict, or for any operation
    /// while a new background job is trying to acquire the application-wide permit.
    pub fn reserve_background(&mut self, target: RemoteTarget<'_>) -> Result<u64, TrunkError> {
        let user_waits = self
            .waiters
            .values()
            .any(|waiter| waiter.common == target.common);
        if !self.operations.is_empty()
            || user_waits
            || self.ref_reconciliations.contains_key(target.common)
        {
            return Err(operation_in_progress());
        }

        self.reserve(target, OperationKind::Background)
    }

    /// # Errors
    /// Returns `op_in_progress` for a shared-repository conflict.
    #[cfg(any(test, feature = "test-util"))]
    pub fn reserve_foreground(&mut self, target: RemoteTarget<'_>) -> Result<u64, TrunkError> {
        self.reserve(target, OperationKind::Foreground)
    }

    /// The kind of operation holding `target`, a user's one first.
    fn holder(&self, target: RemoteTarget<'_>) -> Option<OperationKind> {
        let mut holder = None;
        for operation in self.operations.values() {
            let holds = [target.path, target.common]
                .iter()
                .any(|place| operation.path == *place || operation.common == *place);
            if !holds {
                continue;
            }
            if operation.kind == OperationKind::Foreground {
                return Some(OperationKind::Foreground);
            }
            holder = Some(OperationKind::Background);
        }
        holder
    }

    fn reserve(
        &mut self,
        target: RemoteTarget<'_>,
        kind: OperationKind,
    ) -> Result<u64, TrunkError> {
        if self.holder(target).is_some() {
            return Err(operation_in_progress());
        }
        self.sequence += 1;
        self.operations.insert(
            self.sequence,
            Operation {
                path: target.path.to_owned(),
                common: target.common.to_owned(),
                kind,
                process: None,
                cancelled: false,
            },
        );
        Ok(self.sequence)
    }

    /// Request cancellation; the executing owner releases its reservation after exit.
    /// A user operation still waiting for a background fetch is the one cancelled,
    /// and the fetch it waits for runs on.
    pub fn cancel(&mut self, path: &str) -> Option<RemoteProcess> {
        let mut waiter_cancelled = false;
        for waiter in self.waiters.values_mut() {
            if waiter.path == path {
                waiter.cancelled = true;
                waiter_cancelled = true;
            }
        }
        if waiter_cancelled {
            self.changed.notify_waiters();
            return None;
        }

        let operation = self
            .operations
            .values_mut()
            .find(|operation| operation.path == path)?;
        operation.cancelled = true;
        let process = operation.process;
        self.changed.notify_waiters();

        process
    }

    /// Request cancellation of a background fetch on `path`, leaving an operation the
    /// user started to finish, since stopping a pull partway can leave a rebase half done.
    pub fn cancel_background(&mut self, path: &str) -> Option<RemoteProcess> {
        let operation = self.operations.values_mut().find(|operation| {
            operation.path == path && operation.kind == OperationKind::Background
        })?;
        operation.cancelled = true;
        let process = operation.process;
        self.changed.notify_waiters();

        process
    }

    fn complete(&mut self, id: u64) {
        if self.operations.remove(&id).is_some() {
            self.changed.notify_waiters();
        }
    }

    fn wait(&mut self, target: RemoteTarget<'_>) -> u64 {
        self.sequence += 1;
        self.waiters.insert(
            self.sequence,
            Waiter {
                path: target.path.to_owned(),
                common: target.common.to_owned(),
                cancelled: false,
            },
        );
        self.changed.notify_waiters();
        self.sequence
    }

    /// One attempt to admit a user operation, `queued` naming its place in line
    /// once it has one.
    fn admit_foreground(
        &mut self,
        target: RemoteTarget<'_>,
        queued: Option<u64>,
        valid: impl Fn() -> bool,
    ) -> Result<Admission, TrunkError> {
        if !valid() {
            return Err(session_closed());
        }
        if queued.is_some_and(|id| self.waiters[&id].cancelled) {
            return Err(operation_cancelled());
        }

        match self.holder(target) {
            None => self
                .reserve(target, OperationKind::Foreground)
                .map(Admission::Reserved),
            Some(OperationKind::Foreground) => Err(operation_in_progress()),
            Some(OperationKind::Background) if queued.is_none() => {
                Ok(Admission::Queued(self.wait(target)))
            }
            Some(OperationKind::Background) => Ok(Admission::StillQueued),
        }
    }

    fn stop_waiting(&mut self, id: u64) {
        if self.waiters.remove(&id).is_some() {
            self.changed.notify_waiters();
        }
    }

    /// Whether a user operation on `path` waits for a background fetch to end.
    #[cfg(any(test, feature = "test-util"))]
    #[must_use]
    pub fn waiting(&self, path: &str) -> bool {
        self.waiters.values().any(|waiter| waiter.path == path)
    }

    /// Resolve once a user operation on `path` waits for a background fetch.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub async fn until_waiting(running: &Mutex<Self>, path: &str) {
        Self::until(running, |registry| registry.waiting(path).then_some(())).await;
    }

    /// Returns what `settled` answers once it answers something, asking again after each
    /// change to the registry. The registry is locked while it answers.
    async fn until<T>(running: &Mutex<Self>, mut settled: impl FnMut(&mut Self) -> Option<T>) -> T {
        let changed = Arc::clone(&running.lock().unwrap().changed);
        loop {
            let mut notified = std::pin::pin!(changed.notified());
            notified.as_mut().enable();
            let answer = settled(&mut running.lock().unwrap());
            if let Some(answer) = answer {
                return answer;
            }
            notified.await;
        }
    }

    fn is_cancelled(&self, id: u64) -> bool {
        self.operations
            .get(&id)
            .is_none_or(|operation| operation.cancelled)
    }
}

/// What one attempt to admit a user operation decided.
enum Admission {
    Reserved(u64),
    Queued(u64),
    StillQueued,
}

fn operation_in_progress() -> TrunkError {
    TrunkError::new(Code::OpInProgress, "A remote operation is already running")
}

pub(crate) fn session_closed() -> TrunkError {
    TrunkError::new(Code::NotOpen, "Repository session was closed")
}

pub(crate) fn operation_cancelled() -> TrunkError {
    TrunkError::new(Code::Cancelled, "Remote operation cancelled")
}

#[cfg(test)]
mod tests;
