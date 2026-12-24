use crate::commit_id::CommitId;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HistoryStart {
    pub commit: CommitId,
    pub path: Vec<u8>,
}

impl HistoryStart {
    #[must_use]
    pub fn new(commit: impl Into<CommitId>, path: impl Into<Vec<u8>>) -> Self {
        Self {
            commit: commit.into(),
            path: path.into(),
        }
    }
}
