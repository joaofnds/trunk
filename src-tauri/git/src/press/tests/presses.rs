use std::ops::RangeInclusive;

use crate::line_origin::UncommittedChange;
use crate::line_span::LineSpan;
use crate::press::Press;

pub(super) fn steps(press: &Press) -> Vec<UncommittedChange> {
    press.steps.iter().map(|step| step.change).collect()
}

pub(super) fn starts(press: &Press) -> Vec<(String, Option<RangeInclusive<u32>>)> {
    press
        .starts
        .iter()
        .map(|reached| {
            (
                reached.start.commit.to_string(),
                reached.lines.map(LineSpan::range),
            )
        })
        .collect()
}

pub(super) fn at(
    commit: &str,
    lines: Option<RangeInclusive<u32>>,
) -> (String, Option<RangeInclusive<u32>>) {
    (commit.to_owned(), lines)
}
