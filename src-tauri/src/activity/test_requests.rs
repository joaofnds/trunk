//! Asking for admission the way the window and the native menu do.

use super::admission::Request;
use super::{Activity, ActivityError, ActivityState, UpdatePermit};

impl ActivityState {
    pub(super) fn command(&self, name: &str) -> Result<Activity, ActivityError> {
        self.admit(&Request::Command { name, permit: None })
    }

    pub(super) fn command_with(
        &self,
        permit: &UpdatePermit,
        name: &str,
    ) -> Result<Activity, ActivityError> {
        self.admit(&Request::Command {
            name,
            permit: Some(permit.clone()),
        })
    }
}
