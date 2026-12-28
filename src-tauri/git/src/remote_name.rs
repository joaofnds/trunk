use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// Its name in the config, or the address a branch's own settings give in place of one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct RemoteName(pub String);

impl RemoteName {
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

    /// # Errors
    ///
    /// Returns `no_remote` when the repository has none, and the git error when the config
    /// will not read.
    pub fn require_any(repo: &git2::Repository) -> Result<(), TrunkError> {
        if Self::configured(repo)?.is_empty() {
            return Err(TrunkError::new(
                Code::NoRemote,
                "This repository has no remote.",
            ));
        }

        Ok(())
    }
}

impl fmt::Display for RemoteName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests;
