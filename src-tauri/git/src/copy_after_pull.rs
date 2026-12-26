use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the user has to know of the copy Trunk takes of their changes before a pull.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CopyAfterPull {
    /// It is still in the stash list, under this name.
    Kept {
        name: String,
    },
    NotSaved {
        why: String,
    },
}
