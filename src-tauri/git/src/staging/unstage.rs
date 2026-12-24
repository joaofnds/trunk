use std::collections::HashSet;
use std::path::Path;

use git2::{Delta, Diff, Index, Repository};

use super::paths::{ensure_no_conflicts, index_path_conflict};
use crate::diff::DiffRequestOptions;
use crate::diff::renames::{Sides, paired_diff};
use crate::error::TrunkError;
use crate::git_path::selected_paths;
use crate::head;
use crate::index_change::change_index;
use crate::index_entry::index_entry;

/// Puts back in the index what HEAD holds for each path in `file_paths`, or leaves the
/// path out on a branch with no commit yet, in one index write.
///
/// # Errors
///
/// Returns `invalid_path` for a path that names no repository file, `file_conflicted`
/// for a path with a conflict, `index_conflict` when restoring would drop another path
/// from the index, and the git error when HEAD or the index will not read or update.
pub fn unstage_paths(repo: &Repository, file_paths: &[impl AsRef<[u8]>]) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }

    let paths = selected_paths(file_paths)?;

    change_index(repo, |index| {
        ensure_no_conflicts(index, &paths)?;
        let Some(head) = head::tree(repo)? else {
            for path in &paths {
                index.remove_path(path)?;
            }
            return Ok(());
        };

        let sides = Sides::Index {
            head: Some(&head),
            index,
        };
        let staged = paired_diff(repo, sides, &DiffRequestOptions::default())?;
        restore_staged_paths(index, &staged, &paths)
    })
}

/// Puts back in the index what HEAD holds for every staged path, or leaves each out on a
/// branch with no commit yet, in one index write. A conflicted path stays conflicted.
///
/// # Errors
///
/// Returns `index_conflict` when restoring would drop a conflicted path from the index,
/// and the git error when HEAD or the index will not read or update.
pub fn unstage_all(repo: &Repository) -> Result<(), TrunkError> {
    change_index(repo, |index| {
        let head = head::tree(repo)?;
        let staged = repo.diff_tree_to_index(head.as_ref(), Some(index), None)?;
        let paths = staged
            .deltas()
            .filter(|delta| delta.status() != Delta::Conflicted)
            .filter_map(|delta| delta.new_file().path())
            .collect();

        restore_staged_paths(index, &staged, &paths)
    })
}

/// The index takes literal paths. A rename is displayed as the destination, so
/// selecting it also restores the source. Removing all selected entries before
/// restoring HEAD lets a file and a directory at the same path trade places.
///
/// # Errors
///
/// Returns `index_conflict` when restoring one would drop another path from the index, and
/// the git error when the index refuses an entry.
pub(crate) fn restore_staged_paths(
    index: &mut Index,
    diff: &Diff<'_>,
    paths: &HashSet<&Path>,
) -> Result<(), TrunkError> {
    let mut restore = Vec::new();
    for delta in diff.deltas() {
        let destination = delta.new_file().path().filter(|path| paths.contains(path));
        if let Some(path) = destination {
            index.remove_path(path)?;
        }

        let head = delta.old_file();
        if let Some(path) = head
            .path()
            .filter(|path| head.exists() && (destination.is_some() || paths.contains(path)))
        {
            if destination != Some(path) {
                index.remove_path(path)?;
            }
            restore.push(index_entry(
                path.as_os_str().as_encoded_bytes(),
                head.id(),
                head.mode().into(),
            ));
        }
    }

    for entry in restore {
        let before = index.len();
        index.add(&entry)?;
        // libgit2 evicts a file's ancestors or descendants if they collide.
        // Every selected path was removed above, so an eviction here would
        // silently unstage a different row. Leave the on-disk index untouched.
        if index.len() != before + 1 {
            return Err(index_path_conflict());
        }
    }

    Ok(())
}
