use std::ops::RangeInclusive;

use crate::error::Code;
use crate::line_span::LineSpan;

pub(super) fn refusal_of(lines: RangeInclusive<u32>) -> Code {
    LineSpan::try_from(lines).unwrap_err().code
}
