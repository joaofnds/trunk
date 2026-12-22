use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use trunk_git::error::{Code, TrunkError};

#[derive(Clone, Copy, Debug)]
pub struct RemoteProcess {
    pub pid: u32,
    termination: Termination,
}

#[derive(Clone, Copy, Debug)]
enum Termination {
    Graceful,
    Forced,
}

impl RemoteProcess {
    #[must_use]
    pub const fn foreground(pid: u32) -> Self {
        Self {
            pid,
            termination: Termination::Graceful,
        }
    }

    #[must_use]
    pub const fn background(pid: u32) -> Self {
        Self {
            pid,
            termination: Termination::Forced,
        }
    }

    /// Stop the operation and its credential/transport children.
    pub fn stop(self) {
        #[cfg(unix)]
        if let Ok(pid) = i32::try_from(self.pid)
            && pid > 0
        {
            // SAFETY: this group is the session our child leads, so it holds only what the child started.
            unsafe {
                libc::kill(
                    -pid,
                    match self.termination {
                        Termination::Graceful => libc::SIGTERM,
                        Termination::Forced => libc::SIGKILL,
                    },
                );
            }
        }
        #[cfg(windows)]
        {
            let _ = trunk_git::child::command("taskkill")
                .args(["/PID", &self.pid.to_string(), "/T", "/F"])
                .output();
        }
    }

    fn stop_and_wait(self) {
        #[cfg(windows)]
        // Hold a handle before termination so exit, rather than taskkill returning,
        // determines when an aborted executor's reservation can be released.
        let process = unsafe {
            windows_sys::Win32::System::Threading::OpenProcess(
                windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE,
                0,
                self.pid,
            )
        };
        Self::background(self.pid).stop();
        #[cfg(windows)]
        if !process.is_null() {
            // SAFETY: OpenProcess returned this owned handle with wait access.
            unsafe {
                windows_sys::Win32::System::Threading::WaitForSingleObject(
                    process,
                    windows_sys::Win32::System::Threading::INFINITE,
                );
                windows_sys::Win32::Foundation::CloseHandle(process);
            }
        }
        #[cfg(unix)]
        if let Ok(pid) = i32::try_from(self.pid)
            && pid > 0
        {
            // SAFETY: we own the child; a null status pointer is permitted. ECHILD
            // means tokio already reaped it. No reservation is released before exit.
            loop {
                let result = unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) };
                if result >= 0
                    || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR)
                {
                    break;
                }
            }
        }
    }
}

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
        let changed = Arc::clone(&running.lock().unwrap().changed);
        loop {
            let mut notified = std::pin::pin!(changed.notified());
            notified.as_mut().enable();
            if running.lock().unwrap().waiting(path) {
                return;
            }
            notified.await;
        }
    }
}

/// What one attempt to admit a user operation decided.
enum Admission {
    Reserved(u64),
    Queued(u64),
    StillQueued,
}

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
        let changed = Arc::clone(&running.lock().unwrap().changed);
        let mut place: Option<WaitingForeground<'a>> = None;
        loop {
            let mut notified = std::pin::pin!(changed.notified());
            notified.as_mut().enable();
            let queued = place.as_ref().map(|waiting| waiting.id);
            let admission = running
                .lock()
                .unwrap()
                .admit_foreground(target, queued, &valid)?;

            match admission {
                Admission::Reserved(id) => {
                    drop(place);
                    return Ok(Self { running, id });
                }
                Admission::Queued(id) => place = Some(WaitingForeground { running, id }),
                Admission::StillQueued => {}
            }
            notified.await;
        }
    }

    /// Resolve once the user cancels this operation or its reservation is gone, for an
    /// operation that waits on something else before it starts its process.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub async fn until_cancelled(&self) {
        let changed = Arc::clone(&self.running.lock().unwrap().changed);
        loop {
            let mut notified = std::pin::pin!(changed.notified());
            notified.as_mut().enable();
            if self.cancelled() {
                return;
            }
            notified.await;
        }
    }

    /// Attach the child only while the reservation still exists. Cancellation before
    /// spawn is remembered, so it cannot lose the newly created process.
    ///
    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    pub fn attach(&self, process: RemoteProcess) {
        let mut running = self.running.lock().unwrap();
        if let Some(operation) = running.operations.get_mut(&self.id) {
            operation.process = Some(process);
            if operation.cancelled {
                process.stop();
            }
        } else {
            process.stop();
        }
    }

    /// # Panics
    ///
    /// Panics when the registry lock is poisoned.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.running
            .lock()
            .unwrap()
            .operations
            .get(&self.id)
            .is_none_or(|operation| operation.cancelled)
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

pub struct RefReconciliation<'a> {
    running: &'a Mutex<RemoteOps>,
    common: String,
}

impl Drop for RefReconciliation<'_> {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap();
        let readers = running.ref_reconciliations.get_mut(&self.common).unwrap();
        *readers -= 1;
        if *readers == 0 {
            running.ref_reconciliations.remove(&self.common);
        }
    }
}

/// Await the executing owner and exclude a new background job through reconciliation.
///
/// # Panics
///
/// Panics when the registry lock is poisoned.
pub async fn wait_background_idle<'a>(
    running: &'a Mutex<RemoteOps>,
    common: &str,
) -> RefReconciliation<'a> {
    let changed = Arc::clone(&running.lock().unwrap().changed);
    loop {
        let mut notified = std::pin::pin!(changed.notified());
        notified.as_mut().enable();
        let admitted = {
            let mut registry = running.lock().unwrap();
            let busy = registry.operations.values().any(|operation| {
                operation.common == common && operation.kind == OperationKind::Background
            });
            if !busy {
                *registry
                    .ref_reconciliations
                    .entry(common.to_owned())
                    .or_default() += 1;
            }
            !busy
        };
        if admitted {
            return RefReconciliation {
                running,
                common: common.to_owned(),
            };
        }
        notified.await;
    }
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
