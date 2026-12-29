mod code;

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use code::Code;

use crate::copy_after_pull::CopyAfterPull;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(rename = "CommandError")]
pub struct TrunkError {
    pub code: Code,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pull_safety_copy: Option<CopyAfterPull>,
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
            working_revision: None,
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
    fn from(error: git2::Error) -> Self {
        Self::new(error.code().into(), error.message())
    }
}

impl From<std::io::Error> for TrunkError {
    fn from(error: std::io::Error) -> Self {
        Self::new(Code::IoError, error.to_string())
    }
}

#[cfg(test)]
mod tests;
