//! Closing Trunk to new work so an update can be installed, and opening it again.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::admission::Phase;
use super::{ActivityError, ActivityState};

/// Names one preparation of an update, so a step meant for an earlier one is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "string")]
pub struct UpdatePermit(String);

impl UpdatePermit {
    pub(super) fn numbered(preparation: u64) -> Self {
        Self(format!("prepare-{preparation}"))
    }
}

impl From<&str> for UpdatePermit {
    fn from(written: &str) -> Self {
        Self(written.to_owned())
    }
}

impl ActivityState {
    /// Close Trunk to new work, when nothing is running.
    ///
    /// # Errors
    ///
    /// Returns busy if work or another preparation is active.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub fn begin_prepare(&self) -> Result<UpdatePermit, ActivityError> {
        let mut admission = self.lock();
        if admission.is_active() || admission.phase != Phase::Open {
            return Err(ActivityError::busy());
        }

        let permit = admission.next_permit();
        admission.phase = Phase::Preparing(permit.clone());
        drop(admission);

        Ok(permit)
    }

    /// Close Trunk to new work now, and enter preparation once the work already running
    /// has settled.
    ///
    /// # Errors
    ///
    /// Returns busy if another preparation is active or Trunk began to exit.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub fn begin_drain(&self) -> Result<UpdatePermit, ActivityError> {
        let mut admission = self.lock();
        if admission.phase != Phase::Open {
            return Err(ActivityError::busy());
        }

        let permit = admission.next_permit();
        admission.phase = Phase::Draining(permit.clone());
        admission.settle_drain();
        drop(admission);

        Ok(permit)
    }

    /// Block until this drain becomes preparation.
    ///
    /// # Errors
    ///
    /// Returns invalid once the drain was cancelled or Trunk began to exit.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub fn wait_for_preparation(&self, permit: &UpdatePermit) -> Result<(), ActivityError> {
        let draining = Phase::Draining(permit.clone());
        let prepared = Phase::Preparing(permit.clone());

        let ended = self.wait_while(|admission| admission.phase == draining);

        if ended.phase == prepared {
            Ok(())
        } else {
            Err(ActivityError::invalid())
        }
    }

    /// Move on to the install, once the window has written what it had not saved.
    ///
    /// # Errors
    ///
    /// Returns invalid for a stale permit and busy while a write is unsettled.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub(crate) fn finish_prepare(&self, permit: &UpdatePermit) -> Result<(), ActivityError> {
        let mut admission = self.lock();
        if admission.phase != Phase::Preparing(permit.clone()) {
            return Err(ActivityError::invalid());
        }
        if admission.is_active() {
            return Err(ActivityError::busy());
        }

        admission.phase = Phase::Installing(permit.clone());
        drop(admission);

        Ok(())
    }

    /// End a drain at once, or preparation once its writes have settled.
    ///
    /// # Errors
    ///
    /// Returns invalid once installation began or for a stale permit, and busy while a
    /// write is unsettled.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub fn cancel_prepare(&self, permit: &UpdatePermit) -> Result<(), ActivityError> {
        let mut admission = self.lock();
        match &admission.phase {
            Phase::Draining(current) if current == permit => {}
            Phase::Preparing(current) if current == permit => {
                if admission.is_active() {
                    return Err(ActivityError::busy());
                }
            }
            _ => return Err(ActivityError::invalid()),
        }

        admission.phase = Phase::Open;
        drop(admission);
        self.0.changed.notify_all();

        Ok(())
    }

    /// Open Trunk again after an install that left the running program intact.
    ///
    /// # Errors
    ///
    /// Returns invalid unless this permit owns the install.
    ///
    /// # Panics
    ///
    /// Panics if the admission mutex is poisoned.
    pub(crate) fn recover_install(&self, permit: &UpdatePermit) -> Result<(), ActivityError> {
        let mut admission = self.lock();
        if admission.phase != Phase::Installing(permit.clone()) {
            return Err(ActivityError::invalid());
        }

        admission.phase = Phase::Open;
        drop(admission);

        Ok(())
    }
}

#[cfg(test)]
mod tests;
