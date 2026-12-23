use serde::Serialize;
use trunk_git::error::{Code, TrunkError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActivityError {
    pub code: Code,
    pub message: &'static str,
}

impl ActivityError {
    pub(super) const fn busy() -> Self {
        Self {
            code: Code::UpdateBusy,
            message: "Trunk is busy or preparing an update",
        }
    }

    pub(super) const fn invalid() -> Self {
        Self {
            code: Code::UpdatePermitInvalid,
            message: "Update preparation is no longer current",
        }
    }
}

impl From<ActivityError> for TrunkError {
    fn from(ActivityError { code, message }: ActivityError) -> Self {
        Self::new(code, message)
    }
}
