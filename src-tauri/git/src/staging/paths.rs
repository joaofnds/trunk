use std::collections::HashSet;
use std::path::Path;

use git2::{Index, Repository};

use super::user_converted;
use crate::error::{Code, TrunkError};
use crate::git_path::{display_git_path, selected_paths};
use crate::index_change::change_index;
use crate::users_git::UsersGit;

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

#[cfg(test)]
mod tests;
