use serde::Serialize;
use ts_rs::TS;

/// How much a commit or the working tree changes, for the graph's Diff column.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct DiffStat {
    pub insertions: usize,
    pub deletions: usize,
    pub files_changed: usize,
}
