use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use git2::{Repository, Status};

use super::{DiscardBatch, EmptyParent, batch::submodules_stay};
use crate::error::{Code, TrunkError};
use crate::git_path::{git_path, selected_paths};
use crate::intent_to_add;
use crate::staging::paths::ensure_no_conflicts;
use crate::status::{Entries, dirty_status_options};
use crate::write_gate;

/// Throw away the named paths' working-tree changes, keeping what is staged, and delete
/// an untracked one.
///
/// A path with no working-tree change fails the call before anything is
/// written. Untracked files are deleted before tracked files are restored from the
/// index. A later failure does not bring back what is already gone.
///
/// # Errors
///
/// Returns `file_not_found` when a path has no working-tree change, `unsupported` when one
/// is a submodule, `bare_repo` for a repository with no working tree, `io_error` when an
/// untracked file will not delete, and the git error when the checkout fails.
pub fn discard_paths(repo: &Repository, file_paths: &[impl AsRef<[u8]>]) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }

    write_gate::hold(repo, |repo| {
        let paths = selected_paths(file_paths)?;
        let mut batch = DiscardBatch::inspect(repo, paths.iter().copied())?;
        ensure_no_conflicts(&repo.index()?, &paths)?;
        let ChangedPaths { tracked, untracked } = changed_paths(repo, &paths)?;

        intent_to_add::unmark(repo, &untracked)?;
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

        batch.restore_from_index(&tracked)
    })
}

/// Throw away the working-tree changes the user confirmed, keeping what is staged,
/// and delete the confirmed untracked files too.
///
/// A change made after the user saw the list stays, and a confirmed one already
/// gone counts as discarded.
///
/// # Errors
///
/// Returns `bare_repo` for a repository with no working tree, the git error when the
/// checkout fails, and once every other change is gone, `io_error` naming an untracked file
/// that would not delete, or `unsupported` naming the submodules, which stay.
pub fn discard_all(repo: &Repository, confirmed: &[impl AsRef<[u8]>]) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        let confirmed = selected_paths(confirmed)?;
        let mut batch = DiscardBatch::inspect(repo, confirmed.iter().copied())?;
        let entries = Entries::read(repo, &mut dirty_status_options())?;
        let confirmed_entries = || {
            entries.iter().filter(|entry| {
                git_path(entry.path_bytes()).is_ok_and(|path| confirmed.contains(path))
            })
        };

        ensure_no_conflicts(&repo.index()?, &confirmed)?;
        // A directory listed whole is a repository nested in this one, and deleting it
        // would take its history, so it stays, as `git clean -fd` leaves it.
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
        let (submodules, files): (Vec<_>, Vec<_>) = changed_paths
            .into_iter()
            .partition(|path| batch.holds_a_submodule(path));

        // A new file can stand where a tracked one goes back, and a new attributes file
        // would change what is written.
        intent_to_add::unmark(repo, &untracked_paths)?;
        let deleted = delete_untracked(&mut batch, &untracked_paths);
        batch.restore_from_index(&files)?;
        deleted?;

        report_what_stayed(&submodules)
    })
}

/// Every file is tried, so one that will not delete leaves only itself behind, and the
/// user hears about it rather than being told all went. A file already gone is as
/// discarded as the user asked.
fn delete_untracked(batch: &mut DiscardBatch<'_>, paths: &[PathBuf]) -> Result<(), TrunkError> {
    let mut undeleted = Vec::new();
    for file_path in paths {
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
}

fn report_what_stayed(submodules: &[PathBuf]) -> Result<(), TrunkError> {
    if submodules.is_empty() {
        return Ok(());
    }

    let refusal = submodules_stay(submodules);
    Err(TrunkError::new(
        refusal.code,
        format!("Every other change was discarded. {}", refusal.message),
    ))
}

struct ChangedPaths<'a> {
    tracked: Vec<&'a Path>,
    untracked: Vec<&'a Path>,
}

fn changed_paths<'a>(
    repo: &Repository,
    paths: &HashSet<&'a Path>,
) -> Result<ChangedPaths<'a>, TrunkError> {
    let mut opts = dirty_status_options();
    for path in paths {
        opts.pathspec(*path);
    }
    opts.disable_pathspec_match(true);
    let status_by_path: HashMap<Vec<u8>, Status> = Entries::read(repo, &mut opts)?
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

const TRACKED_WORKTREE_CHANGE: Status = Status::WT_MODIFIED
    .union(Status::WT_DELETED)
    .union(Status::WT_RENAMED)
    .union(Status::WT_TYPECHANGE);

#[cfg(all(test, unix))]
mod tests;
