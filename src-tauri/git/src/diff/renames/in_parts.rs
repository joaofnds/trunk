//! Pairs a diff that deleted and added many files without comparing every deleted file
//! with every added one, as libgit2 would.
//!
//! libgit2 pairs within one diff, and a diff it has paired once cannot be paired again: a
//! deleted file like a moved one then fails with an internal error. So each part of the
//! change is a diff of its own, paired once, and the parts are merged.

use std::collections::HashSet;

use git2::Diff;

use super::unpaired::{File, Unpaired, other_paths};
use super::{RENAMED, Source, Stop, most_comparisons, pair, pair_identical};

/// How many moves are paired in one diff, so that comparing each with each stays quick.
/// Files with the same contents compare by id, some fifty times quicker than by contents.
const IDENTICAL_BATCH: usize = 1000;
const SAME_NAMED_BATCH: usize = 25;

/// How alike git wants two files of one name before it pairs them ahead of the rest.
const LIKELY_RENAMED: u16 = 75;

pub(super) fn paired_in_parts<'r>(
    source: &Source<'r, '_>,
    whole: Diff<'r>,
    mut unpaired: Unpaired,
) -> Result<Diff<'r>, Stop> {
    let mut parts = Vec::new();
    let identical = unpaired.take_identical();
    for batch in identical.chunks(IDENTICAL_BATCH) {
        parts.extend(renames_among(source, batch, pair_identical, &mut unpaired)?);
    }
    let same_named = unpaired.take_same_named();
    for batch in same_named.chunks(SAME_NAMED_BATCH) {
        let pair_likely = |part: &mut Diff<'_>| pair(part, LIKELY_RENAMED);
        parts.extend(renames_among(source, batch, pair_likely, &mut unpaired)?);
    }

    if !unpaired.is_empty() {
        let mut rest = source.diff_of(&unpaired.paths())?;
        if unpaired.comparisons() <= most_comparisons(source.repo)? {
            pair(&mut rest, RENAMED)?;
        }
        parts.push(rest);
    }

    let others = other_paths(&whole);
    if !others.is_empty() {
        parts.push(source.diff_of(&others)?);
    }

    let mut parts = parts.into_iter();
    let mut merged = parts.next().unwrap_or(whole);
    for part in parts {
        merged.merge(&part)?;
    }
    Ok(merged)
}

/// The renames `pair` finds among `moves`, in one diff. The files of a move that is not a
/// rename go back to `unpaired`.
fn renames_among<'r>(
    source: &Source<'r, '_>,
    moves: &[(File, File)],
    pair: impl Fn(&mut Diff<'_>) -> Result<(), git2::Error>,
    unpaired: &mut Unpaired,
) -> Result<Option<Diff<'r>>, Stop> {
    let mut paths: Vec<&[u8]> = moves
        .iter()
        .flat_map(|(old, new)| [old.path.as_slice(), new.path.as_slice()])
        .collect();

    while !paths.is_empty() {
        let mut part = source.diff_of(&paths)?;
        pair(&mut part)?;
        let left = Unpaired::of(&part);
        if left.is_empty() {
            return Ok(Some(part));
        }

        let not_renamed: HashSet<&[u8]> = left.paths().into_iter().collect();
        paths.retain(|path| !not_renamed.contains(path));
        unpaired.extend(left);
    }
    Ok(None)
}
