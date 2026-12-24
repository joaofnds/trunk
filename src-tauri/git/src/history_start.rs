use crate::commit_id::CommitId;

/// A commit a shown file's history reads back from, with the path the file has there
/// as git holds it.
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
