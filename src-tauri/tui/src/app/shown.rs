use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

/// Nothing else about a commit changes, so what was read of one stands until a deepened
/// history gives it other parents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ReadAt {
    pub(super) refresh: u64,
    pub(super) parents: Option<Vec<CommitId>>,
}

#[derive(Debug)]
pub(super) struct Shown<Key, Read> {
    pub(super) of: Key,
    pub(super) at: ReadAt,
    pub(super) read: Result<Read, TrunkError>,
}

impl<Key: PartialEq, Read> Shown<Key, Read> {
    pub(super) fn answers(&self, wanted: &Key, now: &ReadAt) -> bool {
        self.of == *wanted && (self.at.refresh == now.refresh || self.outlives_a_refresh(now))
    }

    fn outlives_a_refresh(&self, now: &ReadAt) -> bool {
        self.read.is_ok() && self.at.parents.is_some() && self.at.parents == now.parents
    }
}
