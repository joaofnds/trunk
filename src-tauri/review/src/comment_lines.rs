use std::ops::RangeInclusive;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use trunk_git::line_span::LineSpan;
use ts_rs::TS;

/// The lines a comment names. No comment is taken on lines that are no run, but a store
/// can hold one, whose review still has to open and show that comment as orphaned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct CommentLines {
    start_line: u32,
    end_line: u32,
}

impl CommentLines {
    pub(crate) fn stored(lines: RangeInclusive<u32>) -> Self {
        let (start_line, end_line) = lines.into_inner();

        Self {
            start_line,
            end_line,
        }
    }

    #[must_use]
    pub const fn start(self) -> u32 {
        self.start_line
    }

    #[must_use]
    pub const fn end(self) -> u32 {
        self.end_line
    }

    pub(crate) fn run(self) -> Option<LineSpan> {
        LineSpan::try_from(self.start_line..=self.end_line).ok()
    }
}

impl From<LineSpan> for CommentLines {
    fn from(run: LineSpan) -> Self {
        Self::stored(run.range())
    }
}

#[derive(Deserialize)]
struct SentLines {
    start_line: u32,
    end_line: u32,
}

impl<'de> Deserialize<'de> for CommentLines {
    fn deserialize<D: Deserializer<'de>>(sent: D) -> Result<Self, D::Error> {
        let sent = SentLines::deserialize(sent)?;

        LineSpan::try_from(sent.start_line..=sent.end_line)
            .map(Self::from)
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
