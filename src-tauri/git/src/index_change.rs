use std::time::SystemTime;

use git2::{Index, Repository};

use crate::error::{Code, TrunkError};
use crate::write_gate;

const TRIES: usize = 3;

/// Runs `change` on the index as it is on disk now, and writes what it made. A change
/// refused, or not written, leaves the repository's copy of the index as the file on disk
/// is.
///
/// What another git stages while `change` runs is kept, by running `change` again on the
/// index that git wrote. `index.lock` is not held meanwhile, since closing the app would
/// leave the lock behind and stop every git in the repository.
///
/// # Errors
///
/// Returns what `change` refuses, `git_locked` when other gits keep changing the index,
/// and the git error when the index will not read or write.
pub fn change_index(
    repo: &Repository,
    change: impl Fn(&mut Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| change_index_in_turn(repo, change))
}

/// [`change_index`] for a writer that already holds the repository's gate.
pub(crate) fn change_index_in_turn(
    repo: &Repository,
    change: impl Fn(&mut Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    let mut index = repo.index()?;

    let written = change_and_write(&mut index, change);
    if written.is_err() {
        index.read(true)?;
    }

    written
}

fn change_and_write(
    index: &mut Index,
    change: impl Fn(&mut Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    for _ in 0..TRIES {
        let before = version_on_disk(index);
        index.read(true)?;
        change(index)?;

        if version_on_disk(index) == before {
            return Ok(index.write()?);
        }
    }

    Err(TrunkError::new(
        Code::GitLocked,
        "Another Git operation kept changing what is staged. Try again once it finishes.",
    ))
}

fn version_on_disk(index: &Index) -> Option<(SystemTime, u64)> {
    let file = std::fs::metadata(index.path()?).ok()?;

    Some((file.modified().ok()?, file.len()))
}
