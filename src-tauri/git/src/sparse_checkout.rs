//! The files a sparse checkout leaves out of the working tree.

use git2::{Index, IndexEntryExtendedFlag};
use std::path::Path;

/// Whether git keeps the staged file at `path` out of the working tree on purpose. libgit2
/// reports one as deleted, and git reports nothing.
#[must_use]
pub fn leaves_out(index: &Index, path: &Path) -> bool {
    index.get_path(path, 0).is_some_and(|entry| {
        IndexEntryExtendedFlag::from_bits_truncate(entry.flags_extended).is_skip_worktree()
    })
}
