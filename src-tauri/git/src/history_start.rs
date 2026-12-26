use crate::commit_id::CommitId;
use crate::git_path::GitPath;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HistoryStart {
    pub commit: CommitId,
    pub path: GitPath,
}

impl HistoryStart {
    #[must_use]
    pub fn new(commit: impl Into<CommitId>, path: impl Into<GitPath>) -> Self {
        Self {
            commit: commit.into(),
            path: path.into(),
        }
    }
}
