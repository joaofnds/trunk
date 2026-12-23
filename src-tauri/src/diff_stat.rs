use serde::Serialize;
use trunk_git::error::TrunkError;
use ts_rs::TS;

/// How much a commit or the working tree changes, for the graph's Diff column.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct DiffStat {
    pub insertions: usize,
    pub deletions: usize,
    pub files_changed: usize,
}

impl DiffStat {
    /// How much `diff` changes, read without building the lines of each patch.
    ///
    /// # Errors
    ///
    /// Returns the git error when the diff cannot be counted.
    pub fn of(diff: &git2::Diff<'_>) -> Result<Self, TrunkError> {
        let stats = diff.stats()?;

        Ok(Self {
            insertions: stats.insertions(),
            deletions: stats.deletions(),
            files_changed: stats.files_changed(),
        })
    }
}
