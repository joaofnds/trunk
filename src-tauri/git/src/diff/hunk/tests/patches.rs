use crate::diff::hunk::{Hunk, hunks_of};

pub(super) fn hunks_between(old: &[u8], new: &[u8]) -> Vec<Hunk> {
    let patch = git2::Patch::from_buffers(old, None, new, None, None).unwrap();

    hunks_of(&patch).unwrap()
}
