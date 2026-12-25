use std::ops::RangeInclusive;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::error::{Code, TrunkError};

/// A run of a file's lines, numbered from 1, the first and the last included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct LineSpan {
    first: u32,
    last: u32,
}

impl LineSpan {
    #[must_use]
    pub const fn first(self) -> u32 {
        self.first
    }

    #[must_use]
    pub const fn last(self) -> u32 {
        self.last
    }

    #[must_use]
    pub const fn range(self) -> RangeInclusive<u32> {
        self.first..=self.last
    }
}

impl TryFrom<RangeInclusive<u32>> for LineSpan {
    type Error = TrunkError;

    fn try_from(lines: RangeInclusive<u32>) -> Result<Self, Self::Error> {
        let (first, last) = lines.into_inner();
        if first == 0 || last < first {
            return Err(TrunkError::new(
                Code::InvalidRange,
                format!("Lines {first} to {last} are no run of a file's lines."),
            ));
        }

        Ok(Self { first, last })
    }
}

#[derive(Deserialize)]
struct SentLines {
    first: u32,
    last: u32,
}

impl<'de> Deserialize<'de> for LineSpan {
    fn deserialize<D: Deserializer<'de>>(sent: D) -> Result<Self, D::Error> {
        let sent = SentLines::deserialize(sent)?;

        Self::try_from(sent.first..=sent.last).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
