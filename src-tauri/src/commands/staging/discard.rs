use std::collections::{HashMap, HashSet};
use std::path::Path;

use git2::{Status, StatusOptions};
use tauri::State;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::{git_path, selected_paths};
use trunk_git::staging::{DiscardBatch, EmptyParent, ensure_no_conflicts};

use super::on_repository;
use crate::git_path::GitPath;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        discard_file_inner(&path, &file_path, repos)
    })
    .await
}

/// Throw away one path's working-tree changes, keeping what is staged, and
/// delete it when untracked.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `file_not_found`
/// when the path has no working-tree change, `bare_repo` for a repository with
/// no working tree, `io_error` when an untracked file will not delete, and the
/// git error when the checkout fails.
pub fn discard_file_inner(
    path: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    discard_files_inner(path, &[file_path], state_map)
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_files(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        discard_files_inner(&path, &file_paths, repos)
    })
    .await
}

/// Throw away the named paths' working-tree changes, keeping what is staged.
///
/// A path with no working-tree change fails the call before anything is
/// written. Tracked files are restored from the index before untracked
/// files are deleted. A later failure leaves earlier restores in place.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `file_not_found`
/// when a path has no working-tree change, `bare_repo` for a repository with
/// no working tree, `io_error` when an untracked file will not delete, and the
/// git error when the checkout fails.
pub fn discard_files_inner(
    path: &str,
    file_paths: &[impl AsRef<[u8]>],
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }

    state_map.hold_for_writing(path, |repo| {
        let paths = selected_paths(file_paths)?;
        let mut batch = DiscardBatch::inspect(repo, paths.iter().copied())?;
        ensure_no_conflicts(&repo.index()?, &paths)?;
        let ChangedPaths { tracked, untracked } = changed_paths(repo, &paths)?;

        batch.restore_from_index(&tracked)?;

        for file_path in untracked {
            batch
                .remove_untracked(file_path, EmptyParent::Keep)
                .map_err(|e| {
                    TrunkError::new(
                        Code::IoError,
                        format!("Failed to delete {}: {e}", file_path.display()),
                    )
                })?;
        }

        Ok(())
    })
}

/// Paths with a working-tree change, by whether the index holds the file.
struct ChangedPaths<'a> {
    tracked: Vec<&'a Path>,
    untracked: Vec<&'a Path>,
}

/// Sorts `paths` by what discarding each takes, refusing one with nothing to discard.
fn changed_paths<'a>(
    repo: &git2::Repository,
    paths: &HashSet<&'a Path>,
) -> Result<ChangedPaths<'a>, TrunkError> {
    let mut opts = StatusOptions::new();
    for path in paths {
        opts.pathspec(*path);
    }
    opts.disable_pathspec_match(true)
        .include_untracked(true)
        .include_ignored(false)
        .recurse_untracked_dirs(true);
    let status_by_path: HashMap<Vec<u8>, Status> = repo
        .statuses(Some(&mut opts))?
        .iter()
        .map(|entry| (entry.path_bytes().to_vec(), entry.status()))
        .collect();

    let mut changed = ChangedPaths {
        tracked: Vec::new(),
        untracked: Vec::new(),
    };
    for path in paths {
        let status = status_by_path
            .get(path.as_os_str().as_encoded_bytes())
            .copied()
            .unwrap_or(Status::CURRENT);
        if status.contains(Status::WT_NEW) {
            changed.untracked.push(*path);
        } else if status.intersects(TRACKED_WORKTREE_CHANGE) {
            changed.tracked.push(*path);
        } else {
            return Err(TrunkError::new(
                Code::FileNotFound,
                format!("File not in working tree changes: {}", path.display()),
            ));
        }
    }
    Ok(changed)
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_all(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        discard_all_inner(&path, &file_paths, repos)
    })
    .await
}

/// Throw away the working-tree changes the user confirmed, keeping what is staged,
/// and delete the confirmed untracked files too.
///
/// A change made after the user saw the list stays, and a confirmed one already
/// gone counts as discarded.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `bare_repo` for a
/// repository with no working tree, the git error when the checkout fails, and
/// `io_error` naming an untracked file that would not delete, once every other
/// one is deleted.
pub fn discard_all_inner(
    path: &str,
    file_paths: &[impl AsRef<[u8]>],
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        let mut opts = StatusOptions::new();
        opts.include_untracked(true)
            .include_ignored(false)
            .recurse_untracked_dirs(true);

        let confirmed = selected_paths(file_paths)?;
        let mut batch = DiscardBatch::inspect(repo, confirmed.iter().copied())?;
        let statuses = repo.statuses(Some(&mut opts))?;
        let confirmed_entries = || {
            statuses.iter().filter(|entry| {
                git_path(entry.path_bytes()).is_ok_and(|path| confirmed.contains(path))
            })
        };

        ensure_no_conflicts(&repo.index()?, &confirmed)?;
        // Collect untracked file paths before checkout. A directory listed whole is
        // a repository nested in this one, and deleting it would take its history,
        // so it stays, as `git clean -fd` leaves it.
        let untracked_paths = confirmed_entries()
            .filter(|entry| entry.status().contains(Status::WT_NEW))
            .filter_map(|entry| {
                let raw = entry.path_bytes();
                (!raw.ends_with(b"/")).then(|| git_path(raw).map(Path::to_owned))
            })
            .collect::<Result<Vec<_>, _>>()?;

        // Naming the changed paths keeps a conflicted file's resolution in progress:
        // a checkout of every path rewrites its conflict markers, and libgit2's
        // skip_unmerged deletes it.
        let changed_paths = confirmed_entries()
            .filter(|entry| entry.status().intersects(TRACKED_WORKTREE_CHANGE))
            .map(|entry| git_path(entry.path_bytes()).map(Path::to_owned))
            .collect::<Result<Vec<_>, _>>()?;

        batch.restore_from_index(&changed_paths)?;

        // Every file is tried, so one that will not delete leaves only itself
        // behind, and the user hears about it rather than being told all went.
        // A file already gone is as discarded as the user asked.
        let mut undeleted = Vec::new();
        for file_path in &untracked_paths {
            match batch.remove_untracked(file_path, EmptyParent::Remove) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => undeleted.push((file_path, e)),
            }
        }

        match undeleted.as_slice() {
            [] => Ok(()),
            [(file_path, e), rest @ ..] => {
                let more = match rest.len() {
                    0 => String::new(),
                    n => format!(" and {n} more"),
                };
                Err(TrunkError::new(
                    Code::IoError,
                    format!("Failed to delete {}{more}: {e}", file_path.display()),
                ))
            }
        }
    })
}

/// A working-tree change to a file the index already tracks.
const TRACKED_WORKTREE_CHANGE: Status = Status::WT_MODIFIED
    .union(Status::WT_DELETED)
    .union(Status::WT_RENAMED)
    .union(Status::WT_TYPECHANGE);
