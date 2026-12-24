use std::collections::BTreeSet;
use std::ops::RangeInclusive;

/// The most ranges of lines one `git blame` run credits. Past it the ranges join into
/// one, since crediting lines no one asked for costs less than an argument list too
/// long to run.
pub(crate) const MAX_RANGES: usize = 256;

/// `lines` as the fewest ranges of consecutive lines, joined into one past
/// [`MAX_RANGES`].
#[must_use]
pub(crate) fn ranges(lines: &BTreeSet<u32>) -> Vec<RangeInclusive<u32>> {
    let mut ranges: Vec<RangeInclusive<u32>> = Vec::new();
    for &line in lines {
        match ranges.last_mut() {
            Some(last) if *last.end() + 1 == line => *last = *last.start()..=line,
            _ => ranges.push(line..=line),
        }
    }
    if ranges.len() > MAX_RANGES
        && let (Some(first), Some(last)) = (lines.first(), lines.last())
    {
        return std::iter::once(*first..=*last).collect();
    }

    ranges
}

#[cfg(test)]
mod tests;
