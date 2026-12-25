//! Git takes a file whose size is not the one in the index for changed, without reading it.
//! A discard writes a file with the line endings the settings now ask for, which can leave it
//! another size than it had when it was staged.

use std::path::Path;

use cap_std::fs::Dir;
use git2::Repository;

use crate::error::TrunkError;
use crate::index_change::change_index_in_turn;

/// Has git read each of `paths` whose size changed the next time it looks at them, for a
/// writer that already holds the repository's gate.
pub(super) fn forget_outdated(
    repo: &Repository,
    root: &Dir,
    paths: &[impl AsRef<Path>],
) -> Result<(), TrunkError> {
    let index = repo.index()?;
    let outdated: Vec<_> = paths
        .iter()
        .map(AsRef::as_ref)
        .filter(|path| {
            let recorded = index.get_path(path, 0).map(|entry| entry.file_size);
            let found = root.symlink_metadata(path).map(|metadata| metadata.len());
            recorded
                .zip(found.ok())
                .is_some_and(|(recorded, found)| recorded != 0 && u64::from(recorded) != found)
        })
        .collect();
    if outdated.is_empty() {
        return Ok(());
    }

    change_index_in_turn(repo, |index| {
        for path in &outdated {
            if let Some(mut entry) = index.get_path(path, 0) {
                entry.file_size = 0;
                index.add(&entry)?;
            }
        }

        Ok(())
    })
}
