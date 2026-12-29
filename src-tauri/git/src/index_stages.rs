use std::path::Path;

/// A file with no conflict is stage 0. One with a conflict is in the others, as the base,
/// our side and theirs.
pub const EVERY: [i32; 4] = [0, 1, 2, 3];
const CONFLICTED: [i32; 3] = [1, 2, 3];

pub(crate) fn hold_a_conflict(index: &git2::Index, path: &Path) -> bool {
    CONFLICTED
        .into_iter()
        .any(|stage| index.get_path(path, stage).is_some())
}
