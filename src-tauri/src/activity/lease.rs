//! Work Trunk admitted, which counts as running until the last copy of its lease drops.

use std::sync::Arc;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::admission::Save;
use super::{ActivityError, ActivityState};

#[derive(Debug, Clone)]
pub struct Activity(Arc<Lease>);

#[derive(Debug)]
struct Lease {
    state: ActivityState,
    save: Option<Save>,
}

impl Activity {
    pub(super) fn holding(state: ActivityState, save: Option<Save>) -> Self {
        Self(Arc::new(Lease { state, save }))
    }

    /// Admit an independently scheduled worker.
    ///
    /// # Errors
    ///
    /// Returns busy while an update owns admission.
    ///
    /// # Panics
    ///
    /// Panics if managed activity state is missing or its mutex is poisoned.
    pub(crate) fn for_app<R: Runtime>(app: &AppHandle<R>) -> Result<Self, ActivityError> {
        app.state::<ActivityState>().acquire()
    }

    /// Keep admission through the real blocking closure even if its caller is dropped.
    pub(crate) fn spawn_blocking<F, T>(&self, work: F) -> tauri::async_runtime::JoinHandle<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let lease = Arc::clone(&self.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            work()
        })
    }

    /// Runs `work` as [`spawn_blocking`](Self::spawn_blocking) does and waits for its answer.
    pub(crate) async fn run_blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
    ) -> Result<T, TrunkError> {
        self.spawn_blocking(work)
            .await
            .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut admission = self.state.lock();
        admission.leave(self.save);
        let tabs_saved = self.save == Some(Save::Tabs) && !admission.is_saving_tabs();
        drop(admission);

        self.state.0.changed.notify_all();
        if tabs_saved {
            self.state.0.tab_saves_finished.notify_waiters();
        }
    }
}

#[cfg(test)]
mod tests;
