use trunk_git::error::TrunkError;

#[derive(Debug)]
pub(super) struct Shown<Key, Read> {
    pub(super) of: Key,
    pub(super) revision: u64,
    pub(super) read: Result<Read, TrunkError>,
}

impl<Key: PartialEq, Read> Shown<Key, Read> {
    pub(super) fn answers(&self, wanted: &Key, revision: u64) -> bool {
        self.of == *wanted && self.revision == revision
    }
}
