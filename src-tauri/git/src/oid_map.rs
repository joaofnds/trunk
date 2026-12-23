use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use git2::Oid;

pub type OidMap<V> = HashMap<Oid, V, BuildHasherDefault<OidHasher>>;

pub type OidSet = HashSet<Oid, BuildHasherDefault<OidHasher>>;

/// Takes a commit id's first eight bytes as its hash. The id is a cryptographic hash
/// already, so hashing it again spreads the keys no better.
#[derive(Clone, Copy, Default)]
pub struct OidHasher(u64);

impl Hasher for OidHasher {
    fn write(&mut self, bytes: &[u8]) {
        if let Some(head) = bytes.first_chunk() {
            self.0 = u64::from_ne_bytes(*head);
        }
    }

    fn write_usize(&mut self, _length: usize) {}

    fn finish(&self) -> u64 {
        self.0
    }
}
