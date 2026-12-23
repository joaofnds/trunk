mod code;

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use code::Code;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(rename = "CommandError")]
pub struct TrunkError {
    pub code: Code,
    pub message: String,
    /// The message of the pull safety copy the failed pull kept in the stash list.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pull_safety_copy: Option<String>,
    /// Why the pull ran without a pull safety copy of changes it had to guard.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pull_safety_copy_refused: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub working_revision: Option<String>,
}

impl TrunkError {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            pull_safety_copy: None,
            pull_safety_copy_refused: None,
            working_revision: None,
        }
    }

    #[must_use]
    pub fn with_pull_safety_copy(self, copy: impl Into<String>) -> Self {
        Self {
            pull_safety_copy: Some(copy.into()),
            ..self
        }
    }

    #[must_use]
    pub fn with_pull_safety_copy_refused(self, why: impl Into<String>) -> Self {
        Self {
            pull_safety_copy_refused: Some(why.into()),
            ..self
        }
    }
}

impl fmt::Display for TrunkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TrunkError {}

impl From<git2::Error> for TrunkError {
    fn from(e: git2::Error) -> Self {
        Self::new(e.code().into(), e.message())
    }
}

impl From<std::io::Error> for TrunkError {
    fn from(error: std::io::Error) -> Self {
        Self::new(Code::IoError, error.to_string())
    }
}

#[cfg(test)]
mod tests;
