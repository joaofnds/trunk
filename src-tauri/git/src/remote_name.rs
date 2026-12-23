use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What git calls a remote: its name in the config, or the address a branch's own
/// settings give in place of one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct RemoteName(pub String);

impl RemoteName {
    /// The remotes the repository's config names.
    ///
    /// # Errors
    ///
    /// Returns the git error when the config will not read.
    pub fn configured(repo: &git2::Repository) -> Result<Vec<Self>, git2::Error> {
        let names = repo.remotes()?;

        Ok(names
            .iter()
            .flatten()
            .flatten()
            .map(|name| Self(name.to_owned()))
            .collect())
    }
}

impl fmt::Display for RemoteName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
