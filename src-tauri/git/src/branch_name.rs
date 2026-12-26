use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// A branch's name as git shows it, without `refs/heads/`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, TS)]
pub struct BranchName(String);

impl BranchName {
    /// The name a user typed for a branch to make. Git refuses some it reads happily
    /// on a branch that is already there, such as `HEAD` and one that starts with a dash.
    pub(crate) fn for_a_new_branch(typed: &str) -> Result<Self, TrunkError> {
        if git2::Branch::name_is_valid(typed)? {
            Ok(Self(typed.to_owned()))
        } else {
            Err(TrunkError::new(
                Code::InvalidBranchName,
                format!("'{typed}' is not a valid branch name"),
            ))
        }
    }

    /// The name of a branch that is already there, with a replacement character where its
    /// bytes are not UTF-8.
    pub(crate) fn listed(name: &[u8]) -> Self {
        Self(String::from_utf8_lossy(name).into_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn ref_name(&self) -> String {
        format!("refs/heads/{}", self.0)
    }
}

impl FromStr for BranchName {
    type Err = TrunkError;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        let name = Self(written.to_owned());
        if git2::Reference::is_valid_name(&name.ref_name()) {
            Ok(name)
        } else {
            Err(TrunkError::new(
                Code::InvalidRef,
                format!("'{written}' names no branch"),
            ))
        }
    }
}

impl<'de> Deserialize<'de> for BranchName {
    fn deserialize<D: Deserializer<'de>>(written: D) -> Result<Self, D::Error> {
        String::deserialize(written)?
            .parse()
            .map_err(D::Error::custom)
    }
}

impl fmt::Display for BranchName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests;
