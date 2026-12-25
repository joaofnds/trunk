//! A file marked with `git add -N`, which git knows by name alone. Git lists it as new and
//! leaves it out of a commit. libgit2 takes it for an empty file that is staged.

use std::collections::HashSet;
use std::path::Path;

use git2::{Index, IndexEntry, IndexEntryExtendedFlag, Repository};

use crate::error::TrunkError;
use crate::git_path::git_path;
use crate::index_change::change_index_in_turn;

#[must_use]
pub fn marks(index: &Index, path: &Path) -> bool {
    index
        .get_path(path, 0)
        .is_some_and(|entry| is_marked(&entry))
}

#[must_use]
pub fn marked(index: &Index) -> HashSet<Vec<u8>> {
    index
        .iter()
        .filter(is_marked)
        .map(|entry| entry.path)
        .collect()
}

/// The index as a commit takes it, with no marked file.
///
/// # Errors
///
/// Returns the git error when the index will not read.
pub(crate) fn staged_index(repo: &Repository) -> Result<Index, TrunkError> {
    let mut index = repo.index()?;
    index.read(false)?;
    if !index.iter().any(|entry| is_marked(&entry)) {
        return Ok(index);
    }

    // The repository hands every reader one index, so a change to it would reach them all.
    let file = index.path().expect("a repository's index is a file");
    let mut staged = Index::open(file)?;
    for path in marked(&staged) {
        staged.remove_path(git_path(&path)?)?;
    }

    Ok(staged)
}

/// Takes the marks off `paths`, for a writer that already holds the repository's gate.
///
/// # Errors
///
/// Returns the git error when the index will not read or write.
pub(crate) fn unmark(repo: &Repository, paths: &[impl AsRef<Path>]) -> Result<(), TrunkError> {
    let index = repo.index()?;
    if !paths.iter().any(|path| marks(&index, path.as_ref())) {
        return Ok(());
    }

    change_index_in_turn(repo, |index| {
        for path in paths {
            if marks(index, path.as_ref()) {
                index.remove_path(path.as_ref())?;
            }
        }

        Ok(())
    })
}

fn is_marked(entry: &IndexEntry) -> bool {
    IndexEntryExtendedFlag::from_bits_truncate(entry.flags_extended).is_intent_to_add()
}
