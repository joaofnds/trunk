use std::collections::BTreeMap;

use git2::{Diff, Patch, Repository};
use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::diff::{self, DiffRequestOptions};
use crate::error::TrunkError;
use crate::git_path::{GitPath, ShownPath};
use crate::status::ChangedFile;

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct FileStat {
    #[serde(flatten)]
    pub path: ShownPath,
    pub insertions: usize,
    pub deletions: usize,
}

/// # Errors
///
/// Returns the git error when the commit is missing or its diff will not build.
pub fn commit_file_stats(repo: &Repository, oid: CommitId) -> Result<Vec<FileStat>, TrunkError> {
    let commit = repo.find_commit(oid.oid())?;
    let diff = diff::commit_diff(repo, &commit, &DiffRequestOptions::default())?;

    file_stats(&diff)
}

/// # Errors
///
/// Returns the git error when the diff will not count its lines.
pub fn file_stats(diff: &Diff<'_>) -> Result<Vec<FileStat>, TrunkError> {
    let mut lines_by_path: BTreeMap<GitPath, (usize, usize)> = BTreeMap::new();
    for (position, delta) in diff.deltas().enumerate() {
        let Some(file) = ChangedFile::of(&delta) else {
            continue;
        };

        let (insertions, deletions) = lines_by_path.entry(file.path).or_default();
        if let Some(patch) = Patch::from_diff(diff, position)? {
            let (_context, inserted, deleted) = patch.line_stats()?;
            *insertions += inserted;
            *deletions += deleted;
        }
    }

    Ok(lines_by_path
        .iter()
        .map(|(path, (insertions, deletions))| FileStat {
            path: path.into(),
            insertions: *insertions,
            deletions: *deletions,
        })
        .collect())
}

#[cfg(test)]
mod tests;
