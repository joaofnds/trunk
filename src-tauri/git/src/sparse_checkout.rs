//! The files a sparse checkout leaves out of the working tree, which libgit2 reports as
//! deleted and git does not report at all.

use std::collections::HashSet;
use std::path::Path;

use git2::{Index, IndexEntry, IndexEntryExtendedFlag};

#[must_use]
pub fn leaves_out(index: &Index, path: &Path) -> bool {
    index
        .get_path(path, 0)
        .is_some_and(|entry| is_left_out(&entry))
}

#[must_use]
pub(crate) fn left_out(index: &Index) -> HashSet<Vec<u8>> {
    index
        .iter()
        .filter(is_left_out)
        .map(|entry| entry.path)
        .collect()
}

fn is_left_out(entry: &IndexEntry) -> bool {
    IndexEntryExtendedFlag::from_bits_truncate(entry.flags_extended).is_skip_worktree()
}
