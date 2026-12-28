use crate::conflicted_file::ancestor::{ShownConflict, ancestor_of};
use crate::conflicted_file::tests::git_merges::merge;
use crate::conflicted_file::tests::regions::conflicts;
use crate::conflicted_file::{DEFAULT_MARKER_SIZE, MergeRegion, Sides, regions};

/// The base's lines for each conflict of the merge git makes from the three versions.
pub(super) fn ancestors([ancestor, ours, theirs]: [&str; 3]) -> Vec<Option<Vec<&str>>> {
    let working = merge(ancestor, ours, theirs, |_| {});
    let regions = regions(Sides { ours, theirs }, &working, DEFAULT_MARKER_SIZE).unwrap();

    ancestors_in(&regions, ancestor)
}

pub(super) fn ancestors_in<'a>(
    regions: &[MergeRegion],
    ancestor: &'a str,
) -> Vec<Option<Vec<&'a str>>> {
    conflicts(regions)
        .iter()
        .enumerate()
        .map(|(ordinal, (ours, theirs))| {
            let shown = ShownConflict {
                ordinal,
                ours,
                theirs,
            };

            ancestor_of(shown, regions, ancestor).unwrap()
        })
        .collect()
}
