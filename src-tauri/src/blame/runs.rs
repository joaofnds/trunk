use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Blame {
    pub runs: Vec<BlameRun>,
    pub commits: BTreeMap<CommitId, BlameCommit>,
}

impl Blame {
    pub(super) fn mark_edges(&mut self, edges: &[CommitId]) {
        for edge in edges {
            if let Some(commit) = self.commits.get_mut(edge) {
                commit.boundary = true;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BlameRun {
    /// The run's first line in the blamed file, numbered from 1.
    pub line: u32,
    pub count: u32,
    pub commit: CommitId,
    pub source_path: String,
    pub source_path_bytes: Option<Vec<u8>>,
    pub source_line: u32,
    pub credit: Credit,
    /// The file as it stood in the parent the run's commit changed it from, or none
    /// where that commit added the file or has no parent.
    pub before: Option<FileAtCommit>,
}

impl BlameRun {
    pub(crate) const fn covers(&self, line: u32) -> bool {
        self.line <= line && line < self.line + self.count
    }

    pub(super) fn within(&self, lines: &RangeInclusive<u32>) -> Option<Self> {
        let first = self.line.max(*lines.start());
        let last = (self.line + self.count - 1).min(*lines.end());

        (first <= last).then(|| Self {
            line: first,
            count: last - first + 1,
            source_line: self.source_line + (first - self.line),
            ..self.clone()
        })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub(crate) struct FileAtCommit {
    pub commit: CommitId,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Credit {
    Changed,
    PassedOverIgnored,
    Unblamable,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub(crate) struct BlameCommit {
    pub summary: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    /// History stops at this commit, as at a shallow clone's edge, so the lines may be
    /// older than it.
    pub boundary: bool,
}
