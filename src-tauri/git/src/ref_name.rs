use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A ref's name in full, such as `refs/heads/main`, or as git shortens it, such as
/// `origin/main`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct RefName(pub String);

impl fmt::Display for RefName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
