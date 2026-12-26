mod fetch_held_off;
mod reservation;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::repo_path::RepoPath;
use tokio::sync::Notify;
use trunk_git::child::ProcessGroup;
use trunk_git::error::{Code, TrunkError};

pub(crate) use fetch_held_off::hold_fetch_off;
pub use reservation::RemoteReservation;

#[derive(Debug)]
struct Operation {
    path: RepoPath,
    common: PathBuf,
    kind: OperationKind,
    process: Option<ProcessGroup>,
    cancelled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OperationKind {
    Background,
    Foreground,
}

#[derive(Clone, Copy)]
pub struct RemoteTarget<'a> {
    pub path: &'a RepoPath,
    /// The Git directory the repository's worktrees share. Operations exclude one another
    /// by it, since they write the same refs whichever worktree they run in.
    pub common: &'a Path,
}

#[derive(Debug)]
struct Waiter {
    path: RepoPath,
    common: PathBuf,
    cancelled: bool,
}

#[derive(Debug, Default)]
pub struct RemoteOps {
    operations: HashMap<u64, Operation>,
    waiters: HashMap<u64, Waiter>,
    fetches_held_off: HashMap<PathBuf, usize>,
    sequence: u64,
    quitting: bool,
    changed: Arc<Notify>,
}

impl RemoteOps {
    #[cfg(any(test, feature = "test-util"))]
    #[must_use]
    pub fn busy(&self, path: &RepoPath) -> bool {
        self.operations
            .values()
            .any(|operation| operation.path == *path)
    }

    pub(crate) fn reserve_background(
        &mut self,
        target: RemoteTarget<'_>,
    ) -> Result<u64, TrunkError> {
        if self.quitting {
            return Err(operation_cancelled());
        }

        let user_waits = self
            .waiters
            .values()
            .any(|waiter| waiter.common == target.common);
        if !self.operations.is_empty()
            || user_waits
            || self.fetches_held_off.contains_key(target.common)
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

    fn holder(&self, target: RemoteTarget<'_>) -> Option<OperationKind> {
        self.operations
            .values()
            .find(|operation| operation.common == target.common)
            .map(|operation| operation.kind)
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
                path: target.path.clone(),
                common: target.common.to_path_buf(),
                kind,
                process: None,
                cancelled: false,
            },
        );
        Ok(self.sequence)
    }

    /// A user operation still waiting for a background fetch is the one cancelled, and the
    /// fetch it waits for runs on.
    #[must_use = "the process runs on until it is stopped, which the caller does once the lock is free"]
    pub fn cancel(&mut self, path: &RepoPath) -> Option<ProcessGroup> {
        let mut waiter_cancelled = false;
        for waiter in self.waiters.values_mut() {
            if waiter.path == *path {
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
            .find(|operation| operation.path == *path)?;
        operation.cancelled = true;
        let process = operation.process;
        self.changed.notify_waiters();

        process
    }

    /// An operation the user started is left to finish, since stopping a pull partway can
    /// leave a rebase half done.
    #[must_use = "the process runs on until it is stopped, which the caller does once the lock is free"]
    pub(crate) fn cancel_background(&mut self, path: &RepoPath) -> Option<ProcessGroup> {
        let operation = self.operations.values_mut().find(|operation| {
            operation.path == *path && operation.kind == OperationKind::Background
        })?;
        operation.cancelled = true;
        let process = operation.process;
        self.changed.notify_waiters();

        process
    }

    /// For a program about to exit, which would leave the fetch running past its deadline.
    /// None starts afterwards either.
    pub(crate) fn stop_background(&mut self) {
        self.quitting = true;
        for operation in self.operations.values_mut() {
            if operation.kind == OperationKind::Background {
                operation.cancelled = true;
                if let Some(process) = operation.process {
                    process.stop();
                }
            }
        }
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
                path: target.path.clone(),
                common: target.common.to_path_buf(),
                cancelled: false,
            },
        );
        self.changed.notify_waiters();
        self.sequence
    }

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

    #[cfg(any(test, feature = "test-util"))]
    #[must_use]
    pub(crate) fn waiting(&self, path: &RepoPath) -> bool {
        self.waiters.values().any(|waiter| waiter.path == *path)
    }

    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub async fn until_waiting(running: &Mutex<Self>, path: &RepoPath) {
        Self::until(running, |registry| registry.waiting(path).then_some(())).await;
    }

    /// The registry is locked while `settled` answers.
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
