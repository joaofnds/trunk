use std::collections::HashSet;
use std::path::Path;
use std::time::SystemTime;

use git2::{Delta, Diff, Index, Repository};

use super::user_converted;
use crate::diff::DiffRequestOptions;
use crate::error::{Code, TrunkError};
use crate::git_path::{display_git_path, selected_paths};
use crate::head;
use crate::index_entry::index_entry;
use crate::renames::{Sides, paired_diff};
use crate::users_git::UsersGit;
use crate::write_gate;

/// Stages each path in `file_paths` as the working tree holds it, or its deletion when
/// the working tree holds nothing there, in one index write.
///
/// # Errors
///
/// Returns `bare_repo` for a repository with no working tree, `invalid_path` for a path
/// that names no repository file, `file_conflicted` for a path with a conflict,
/// `io_error` for a path that will not stat, `index_conflict` when staging would drop a
/// path outside the selection from the index, `stage_failed` when the user's git refuses
/// a file only it can convert, and the git error when the index will not update.
pub fn stage_paths(
    repo: &Repository,
    file_paths: &[impl AsRef<[u8]>],
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }

    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "Cannot stage in a bare repository"))?;
    let paths = selected_paths(file_paths)?
        .into_iter()
        .map(index_name)
        .collect();

    change_index(repo, |index| {
        ensure_no_conflicts(index, &paths)?;
        let outside = entries_outside_selection(index, &paths);
        let mut user_converted = Vec::new();
        for path in &paths {
            if !present_in_workdir(&workdir.join(path))? {
                index.remove_path(path)?;
                continue;
            }
            if user_converted::is_at(repo, path)? {
                user_converted.push(path);
                continue;
            }
            // An ordinary directory in place of a tracked file is that
            // file's deletion. libgit2 stages a Git submodule at a directory.
            match add_path(index, path) {
                Err(error) if error.code == Code::GitDirectory => index.remove_path(path)?,
                result => result?,
            }
        }
        user_converted::add(repo, index, &user_converted, users_git)?;
        if entries_outside_selection(index, &paths) != outside {
            return Err(index_path_conflict());
        }

        Ok(())
    })
}

/// The name the index holds `path` under. A status names a repository nested in this one
/// with a slash at the end, which the index refuses.
pub(super) fn index_name(path: &Path) -> &Path {
    path.components().as_path()
}

/// Adds what the working tree holds at `path` to `index`: a file, a link, or the commit a
/// nested repository is at.
///
/// # Errors
///
/// Returns `stage_failed` for a nested repository with no commit, `git_directory` for an
/// ordinary directory, and the git error when the file will not read.
pub(super) fn add_path(index: &mut Index, path: &Path) -> Result<(), TrunkError> {
    index.add_path(path).map_err(|error| {
        if error.code() == git2::ErrorCode::UnbornBranch {
            return TrunkError::new(
                Code::StageFailed,
                format!(
                    "{} is a Git repository with no commits yet, so there is nothing in it to stage. Commit in it first, or add it to .gitignore.",
                    display_git_path(path.as_os_str().as_encoded_bytes()).0
                ),
            );
        }

        error.into()
    })
}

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

/// How often a change is made again because another git wrote the index meanwhile.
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
/// Returns `git_locked` when another git wrote the index during every try, and whatever
/// `change` or the write returns.
pub(super) fn change_index(
    repo: &Repository,
    change: impl Fn(&mut Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        let mut index = repo.index()?;

        let written = change_and_write(&mut index, change);
        if written.is_err() {
            index.read(true)?;
        }

        written
    })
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

/// What tells one write of the index file from the next, or `None` where there is no file.
fn version_on_disk(index: &Index) -> Option<(SystemTime, u64)> {
    let file = std::fs::metadata(index.path()?).ok()?;

    Some((file.modified().ok()?, file.len()))
}

/// Stage and unstage operate on ordinary changes. A conflict which appeared
/// since the list was read goes through the explicit resolution workflow.
///
/// # Errors
///
/// Returns `file_conflicted` naming the first path with a conflict.
pub(super) fn ensure_no_conflicts(index: &Index, paths: &HashSet<&Path>) -> Result<(), TrunkError> {
    for path in paths {
        if (1..=3).any(|stage| index.get_path(path, stage).is_some()) {
            return Err(TrunkError::new(
                Code::FileConflicted,
                format!(
                    "{} now has a conflict. Resolve it from Conflicted files.",
                    display_git_path(path.as_os_str().as_encoded_bytes()).0
                ),
            ));
        }
    }

    Ok(())
}

/// Adding a file can implicitly evict an ancestor or its descendants from the
/// index. Other entries can only disappear during this operation. Count the
/// selection on either side to detect an eviction without walking the index.
fn entries_outside_selection(index: &Index, paths: &HashSet<&Path>) -> usize {
    let selected = paths
        .iter()
        .filter(|path| {
            index
                .get_path(path, 0)
                .is_some_and(|entry| entry.path.as_slice() == path.as_os_str().as_encoded_bytes())
        })
        .count();

    index.len() - selected
}

pub(super) fn index_path_conflict() -> TrunkError {
    TrunkError::new(
        Code::IndexConflict,
        "Include both the file and its conflicting paths in the selection.",
    )
}

/// Whether staging should record the path rather than remove it. `Path::exists()`
/// follows symlinks, so a link whose target is gone reads as deleted and the whole
/// link is dropped from the index; `symlink_metadata` stats the link itself. Only a
/// path that is gone reads as absent: one that will not stat is still there.
fn present_in_workdir(abs_path: &Path) -> Result<bool, TrunkError> {
    match abs_path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!("Cannot read {}: {error}", abs_path.display()),
        )),
    }
}

/// The index takes literal paths. A rename is displayed as the destination, so
/// selecting it also restores the source. Removing all selected entries before
/// restoring HEAD lets a file and a directory at the same path trade places.
fn restore_staged_paths(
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

#[cfg(test)]
mod tests;
