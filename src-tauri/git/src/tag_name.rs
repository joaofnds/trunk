use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// A tag's name as git shows it, without `refs/tags/`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, TS)]
pub struct TagName(String);

impl TagName {
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The ref the tag lives in, `refs/tags/<name>`.
    #[must_use]
    pub fn ref_name(&self) -> String {
        format!("refs/tags/{}", self.0)
    }
}

impl FromStr for TagName {
    type Err = TrunkError;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        let name = Self(written.to_owned());
        if git2::Reference::is_valid_name(&name.ref_name()) {
            Ok(name)
        } else {
            Err(TrunkError::new(
                Code::InvalidRef,
                format!("'{written}' is not a tag name git accepts"),
            ))
        }
    }
}

impl<'de> Deserialize<'de> for TagName {
    fn deserialize<D: Deserializer<'de>>(written: D) -> Result<Self, D::Error> {
        String::deserialize(written)?
            .parse()
            .map_err(D::Error::custom)
    }
}

impl fmt::Display for TagName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests;
