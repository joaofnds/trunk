use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// A commit named by its whole id.
///
/// `git2::Oid` reads part of an id as one padded with zeros, which names no commit, so a
/// shortened id is refused here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(type = "string")]
pub struct CommitId(git2::Oid);

impl CommitId {
    #[must_use]
    pub const fn oid(self) -> git2::Oid {
        self.0
    }

    /// The first seven characters, the length every short id Trunk shows has.
    #[must_use]
    pub fn short(self) -> String {
        format!("{:.7}", self.0.to_string())
    }

    /// The id of `digit` over and over, for a test that names a commit no repository has.
    ///
    /// # Panics
    ///
    /// When `digit` is not a hex digit.
    #[cfg(any(test, feature = "test-util"))]
    #[must_use]
    pub fn repeating(digit: char) -> Self {
        digit
            .to_string()
            .repeat(40)
            .parse()
            .expect("forty hex digits are an id")
    }
}

impl FromStr for CommitId {
    type Err = TrunkError;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        git2::Oid::from_str(written)
            .ok()
            .filter(|oid| oid.to_string().len() == written.len())
            .map(Self)
            .ok_or_else(|| TrunkError::new(Code::InvalidOid, format!("Not a commit id: {written}")))
    }
}

impl<'de> Deserialize<'de> for CommitId {
    fn deserialize<D: Deserializer<'de>>(written: D) -> Result<Self, D::Error> {
        String::deserialize(written)?
            .parse()
            .map_err(D::Error::custom)
    }
}

impl Serialize for CommitId {
    fn serialize<S: Serializer>(&self, written: S) -> Result<S::Ok, S::Error> {
        written.collect_str(self)
    }
}

impl From<git2::Oid> for CommitId {
    fn from(oid: git2::Oid) -> Self {
        Self(oid)
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests;
