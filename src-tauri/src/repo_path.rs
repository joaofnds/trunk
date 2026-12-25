use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[cfg(test)]
pub(crate) mod fixture;

/// What a window calls a repository it opened: its path, with the machine in front where
/// that is another one, as in `tailnet://delta/repo`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct RepoPath(String);

impl RepoPath {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn location(&self) -> &Path {
        Path::new(&self.0)
    }
}

impl From<String> for RepoPath {
    fn from(written: String) -> Self {
        Self(written)
    }
}

impl From<&str> for RepoPath {
    fn from(written: &str) -> Self {
        Self(written.to_owned())
    }
}

impl fmt::Display for RepoPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
