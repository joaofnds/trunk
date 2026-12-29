use std::collections::HashSet;

use super::{Hunk, Line, Origin};
use crate::widen;

/// `hunks` come from a diff that ignores whitespace, so a line it calls unchanged can
/// still differ from the line it is paired with.
#[must_use]
pub fn hidden_whitespace_changes(old: &[u8], new: &[u8], hunks: &[Hunk]) -> usize {
    let old = unchanged(old, hunks, Origin::Delete, |line| line.old_lineno);
    let new = unchanged(new, hunks, Origin::Add, |line| line.new_lineno);
    let hidden: Vec<(usize, usize)> = old
        .zip(new)
        .filter(|((_, before), (_, after))| before != after)
        .map(|((old, _), (new, _))| (old, new))
        .collect();

    hidden
        .chunk_by(|above, below| (above.0 + 1, above.1 + 1) == *below)
        .count()
}

fn unchanged<'a>(
    content: &'a [u8],
    hunks: &[Hunk],
    changed: Origin,
    number: fn(&Line) -> Option<u32>,
) -> impl Iterator<Item = (usize, &'a [u8])> {
    let drawn: HashSet<usize> = hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter(|line| line.origin == changed)
        .filter_map(number)
        .map(widen::index)
        .collect();

    content
        .split_inclusive(|byte| *byte == b'\n')
        .zip(1..)
        .map(|(line, number)| (number, line))
        .filter(move |(number, _)| !drawn.contains(number))
}
