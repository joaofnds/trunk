use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// Any object git stores, named by its whole id. The version of a file a view drew is
/// one, a blob for a file and a commit for a submodule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, TS)]
#[ts(type = "string")]
pub struct ObjectId(git2::Oid);

impl ObjectId {
    #[must_use]
    pub const fn oid(self) -> git2::Oid {
        self.0
    }
}

/// The id `written` spells, or none for part of one, which `git2::Oid` reads as an id
/// padded with zeros that names no object.
pub(crate) fn whole(written: &str) -> Option<git2::Oid> {
    git2::Oid::from_str(written)
        .ok()
        .filter(|oid| oid.to_string().len() == written.len())
}

impl FromStr for ObjectId {
    type Err = TrunkError;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        whole(written).map(Self).ok_or_else(|| {
            TrunkError::new(Code::InvalidOid, format!("Not an object id: {written}"))
        })
    }
}

impl<'de> Deserialize<'de> for ObjectId {
    fn deserialize<D: Deserializer<'de>>(written: D) -> Result<Self, D::Error> {
        String::deserialize(written)?
            .parse()
            .map_err(D::Error::custom)
    }
}

impl Serialize for ObjectId {
    fn serialize<S: Serializer>(&self, written: S) -> Result<S::Ok, S::Error> {
        written.collect_str(&self.0)
    }
}

impl From<git2::Oid> for ObjectId {
    fn from(oid: git2::Oid) -> Self {
        Self(oid)
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests;
