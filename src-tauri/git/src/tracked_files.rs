//! Reads the index and never the working tree, which is what keeps untracked and ignored
//! files out of the file finder.

use crate::error::TrunkError;
use crate::status::{DIRTY_BITS, Entries, dirty_status_options};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TrackedFile {
    pub path: String,
    pub changed: bool,
}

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

fn changed_paths(repo: &git2::Repository) -> Result<HashSet<String>, TrunkError> {
    let mut options = dirty_status_options();
    let entries = Entries::read(repo, &mut options)?;

    Ok(entries
        .iter()
        .filter(|entry| entry.status().intersects(DIRTY_BITS))
        .filter_map(|entry| String::from_utf8(entry.path_bytes().to_vec()).ok())
        .collect())
}

#[cfg(test)]
mod tests;
