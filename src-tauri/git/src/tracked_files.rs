//! Enumerating the files a repository tracks, marking the ones a pending change
//! touches.
//!
//! This is the file finder's source list. It reads the index rather than walking
//! the working tree, which is what keeps untracked and ignored files out: a file
//! git does not track has no index entry, so it cannot appear here and cannot be
//! opened through the finder.
//!
//! "Changed" is [`status::DIRTY_BITS`], the same definition the dirty counters
//! and the graph walk use, so the finder's marking cannot drift from what the
//! rest of the app calls a change.

use crate::error::TrunkError;
use crate::status::{DIRTY_BITS, Entries, dirty_status_options};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// One row of the finder's source list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TrackedFile {
    pub path: String,
    /// Whether a staged or unstaged change touches this file.
    pub changed: bool,
}

/// List every file the repository tracks, marking the ones a pending change touches.
///
/// Paths are the index's own, forward-slash separated and relative to the repo
/// root, sorted so the listing is stable across calls.
///
/// # Errors
///
/// Returns the git error when the index or the status scan will not read.
pub fn tracked_files(repo: &git2::Repository) -> Result<Vec<TrackedFile>, TrunkError> {
    let changed = changed_paths(repo)?;

    let index = repo.index()?;
    let mut files: Vec<TrackedFile> = index
        .iter()
        .filter_map(|entry| String::from_utf8(entry.path).ok())
        .map(|path| TrackedFile {
            changed: changed.contains(&path),
            path,
        })
        .collect();

    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    Ok(files)
}

/// The paths a staged or unstaged change touches, by the app's one definition of dirty.
fn changed_paths(repo: &git2::Repository) -> Result<HashSet<String>, TrunkError> {
    let mut opts = dirty_status_options();
    let entries = Entries::read(repo, &mut opts)?;

    Ok(entries
        .iter()
        .filter(|entry| entry.status().intersects(DIRTY_BITS))
        .filter_map(|entry| String::from_utf8(entry.path_bytes().to_vec()).ok())
        .collect())
}

#[cfg(test)]
mod tests;
