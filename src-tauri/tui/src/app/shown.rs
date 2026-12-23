use trunk_git::error::TrunkError;

/// A read shown in a pane: what it was read for, the revision of the repository it was
/// read from, and the read, which holds the error to show in its place when it failed.
#[derive(Debug)]
pub(super) struct Shown<Key, Read> {
    pub(super) of: Key,
    pub(super) revision: u64,
    pub(super) read: Result<Read, TrunkError>,
}

impl<Key: PartialEq, Read> Shown<Key, Read> {
    /// Whether this is what `wanted` reads as at `revision`.
    pub(super) fn answers(&self, wanted: &Key, revision: u64) -> bool {
        self.of == *wanted && self.revision == revision
    }
}
