use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct GraphRevision(pub(super) u64);

impl GraphRevision {
    #[cfg(any(test, feature = "test-util"))]
    #[must_use]
    pub const fn numbered(number: u64) -> Self {
        Self(number)
    }
}
