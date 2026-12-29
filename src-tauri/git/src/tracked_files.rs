//! Reads the index and never the working tree, which is what keeps untracked and ignored
//! files out of the file finder.

use std::collections::{BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::TrunkError;
use crate::git_path::{GitPath, ShownPath};
use crate::status::{DIRTY_BITS, Entries, dirty_status_options};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TrackedFile {
    #[serde(flatten)]
    pub path: ShownPath,
    pub changed: bool,
}

/// # Errors
///
/// Returns the git error when the index or the status scan will not read.
pub fn tracked_files(repo: &git2::Repository) -> Result<Vec<TrackedFile>, TrunkError> {
    let changed = changed_paths(repo)?;

    let index = repo.index()?;
    let tracked: BTreeSet<GitPath> = index.iter().map(|entry| entry.path.into()).collect();

    Ok(tracked
        .iter()
        .map(|path| TrackedFile {
            changed: changed.contains(path),
            path: path.into(),
        })
        .collect())
}

fn changed_paths(repo: &git2::Repository) -> Result<HashSet<GitPath>, TrunkError> {
    let mut options = dirty_status_options();
    let entries = Entries::read(repo, &mut options)?;

    Ok(entries
        .iter()
        .filter(|entry| entry.status().intersects(DIRTY_BITS))
        .map(|entry| entry.path_bytes().into())
        .collect())
}

#[cfg(test)]
mod tests;
