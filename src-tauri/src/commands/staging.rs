use crate::commands::diff::diff_hunk_of;
use crate::state::{OpenRepos, RepoState};
use crate::types::{
    FileStatus, FileStatusType, GitPath, ShownHunk, WorkingTreeStatus, display_git_path,
};
use git2::{Status, StatusOptions};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::State;
use trunk_git::diff::{
    DiffRequestOptions, head_tree, is_head_unborn, new_diff_options, unstaged_view_diff,
};
use trunk_git::error::TrunkError;
use trunk_git::staging::{
    ensure_no_conflicts, git_path, selected_paths, stage_paths, unstage_paths,
};
use trunk_git::status::{
    Change, ChangedFile, STAGED_BITS, UNSTAGED_BITS, working_tree, working_tree_status_options,
};

/// The staging list's row for `file`, its path shown as text where it is UTF-8.
fn status_file(file: &ChangedFile) -> FileStatus {
    let (path, path_bytes) = display_git_path(&file.path);
    let (old_path, old_path_bytes) = file.old_path.as_deref().map_or((None, None), |old| {
        let (label, raw) = display_git_path(old);
        (Some(label), raw)
    });
    FileStatus {
        path,
        path_bytes,
        old_path,
        old_path_bytes,
        status: match file.change {
            Change::New => FileStatusType::New,
            Change::Modified => FileStatusType::Modified,
            Change::Deleted => FileStatusType::Deleted,
            Change::Renamed => FileStatusType::Renamed,
            Change::Typechange => FileStatusType::Typechange,
            Change::Conflicted => FileStatusType::Conflicted,
        },
        can_take_sides: None,
        is_binary: false,
    }
}

/// The working tree's staged, unstaged and untracked entries.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the status
/// walk fails.
pub fn get_status_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<WorkingTreeStatus, TrunkError> {
    let repo = state_map.open(path)?;
    let tree = working_tree(&repo)?;

    let conflicted = tree
        .conflicted
        .iter()
        .map(|file| {
            let mut row = status_file(file);
            if let Ok(path) = std::str::from_utf8(&file.path) {
                let sides = super::merge_editor::check_text_sides(&repo, path);
                row.can_take_sides = Some(sides.is_ok());
                row.is_binary = sides.is_err_and(|e| e.code == "binary_conflict");
            }
            row
        })
        .collect();

    Ok(WorkingTreeStatus {
        unstaged: tree.unstaged.iter().map(status_file).collect(),
        staged: tree.staged.iter().map(status_file).collect(),
        conflicted,
    })
}

/// Stage one path, recording a deletion when it is gone from the working tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `bare_repo` for a repository with no working tree, and the git error when
/// the index will not update.
pub fn stage_file_inner(
    path: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    stage_files_inner(path, &[file_path], state_map)
}

/// Stage several paths in one index write. An empty list is a no-op.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `bare_repo` for a repository with no working tree, and the git error when
/// the index will not update.
pub fn stage_files_inner(
    path: &str,
    file_paths: &[impl AsRef<[u8]>],
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }
    state_map.hold_for_writing(path, |repo| stage_paths(repo, file_paths))
}

/// Restore one path in the index to its HEAD state.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the index
/// will not update.
pub fn unstage_file_inner(
    path: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    unstage_files_inner(path, &[file_path], state_map)
}

/// Restore several paths in the index to their HEAD state.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the index
/// will not update.
pub fn unstage_files_inner(
    path: &str,
    file_paths: &[impl AsRef<[u8]>],
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }
    state_map.hold_for_writing(path, |repo| unstage_paths(repo, file_paths))
}

/// A working-tree change to a file the index already tracks.
const TRACKED_WORKTREE_CHANGE: Status = Status::WT_MODIFIED
    .union(Status::WT_DELETED)
    .union(Status::WT_RENAMED)
    .union(Status::WT_TYPECHANGE);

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

/// Throw away the named paths' working-tree changes, keeping what is staged.
///
/// Untracked paths are deleted. Tracked ones are restored in one checkout, so
/// the index is written once. A path with no working-tree change fails the
/// call before anything is written. An untracked file that will not delete
/// fails it after the checkout, leaving the tracked paths discarded.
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
        ensure_no_conflicts(&repo.index()?, &paths)?;
        let mut opts = StatusOptions::new();
        for path in &paths {
            opts.pathspec(*path);
        }
        opts.disable_pathspec_match(true)
            .include_untracked(true)
            .include_ignored(false)
            .recurse_untracked_dirs(true);
        let statuses = repo.statuses(Some(&mut opts))?;
        let status_by_path: HashMap<Vec<u8>, Status> = statuses
            .iter()
            .map(|entry| (entry.path_bytes().to_vec(), entry.status()))
            .collect();

        let mut untracked = Vec::new();
        let mut tracked = Vec::new();
        for file_path in paths {
            let status = status_by_path
                .get(file_path.as_os_str().as_encoded_bytes())
                .copied()
                .unwrap_or(Status::CURRENT);
            if status.contains(Status::WT_NEW) {
                untracked.push(file_path);
            } else if status.intersects(TRACKED_WORKTREE_CHANGE) {
                tracked.push(file_path);
            } else {
                return Err(TrunkError::new(
                    "file_not_found",
                    format!("File not in working tree changes: {}", file_path.display()),
                ));
            }
        }

        restore_from_index(repo, &tracked)?;

        if !untracked.is_empty() {
            let workdir = repo.workdir().ok_or_else(|| {
                TrunkError::new("bare_repo", "Cannot discard in a bare repository")
            })?;
            for file_path in untracked {
                std::fs::remove_file(workdir.join(file_path)).map_err(|e| {
                    TrunkError::new(
                        "io_error",
                        format!("Failed to delete {}: {e}", file_path.display()),
                    )
                })?;
            }
        }

        Ok(())
    })
}

/// Restore the named tracked paths in the working tree from the index.
///
/// From the index, not HEAD: a HEAD checkout resets the index entry too and
/// throws away the part of the file the user staged. An empty list restores
/// nothing, where a checkout with no pathspec would restore every path.
fn restore_from_index<S: AsRef<Path>>(
    repo: &git2::Repository,
    paths: &[S],
) -> Result<(), TrunkError> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut checkout = git2::build::CheckoutBuilder::new();
    checkout.force().disable_pathspec_match(true);
    for path in paths {
        checkout.path(path.as_ref());
    }
    repo.checkout_index(None, Some(&mut checkout))?;
    Ok(())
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

        let statuses = repo.statuses(Some(&mut opts))?;
        let workdir = repo
            .workdir()
            .ok_or_else(|| TrunkError::new("bare_repo", "Cannot discard in a bare repository"))?;
        let confirmed = selected_paths(file_paths)?;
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
                (!raw.ends_with(b"/")).then(|| git_path(raw).map(|path| workdir.join(path)))
            })
            .collect::<Result<Vec<PathBuf>, _>>()?;

        // Naming the changed paths keeps a conflicted file's resolution in progress:
        // a checkout of every path rewrites its conflict markers, and libgit2's
        // skip_unmerged deletes it.
        let changed_paths = confirmed_entries()
            .filter(|entry| entry.status().intersects(TRACKED_WORKTREE_CHANGE))
            .map(|entry| git_path(entry.path_bytes()).map(Path::to_owned))
            .collect::<Result<Vec<_>, _>>()?;

        restore_from_index(repo, &changed_paths)?;

        // Every file is tried, so one that will not delete leaves only itself
        // behind, and the user hears about it rather than being told all went.
        // A file already gone is as discarded as the user asked.
        let mut undeleted = Vec::new();
        for file_path in &untracked_paths {
            match std::fs::remove_file(file_path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    undeleted.push((file_path, e));
                    continue;
                }
            }
            // The file's own directory goes too, once nothing else is in it.
            if let Some(parent) = file_path.parent() {
                let _ = std::fs::remove_dir(parent);
            }
        }

        match undeleted.as_slice() {
            [] => Ok(()),
            [(file_path, e), rest @ ..] => {
                let name = file_path.strip_prefix(workdir).unwrap_or(file_path);
                let more = match rest.len() {
                    0 => String::new(),
                    n => format!(" and {n} more"),
                };
                Err(TrunkError::new(
                    "io_error",
                    format!("Failed to delete {}{more}: {e}", name.display()),
                ))
            }
        }
    })
}

/// Stage every change in the working tree, untracked files included, and leave each
/// conflicted file conflicted. Marking one resolved is its own step, which checks the
/// file for conflict markers first.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the index
/// will not update.
pub fn stage_all_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        let mut index = repo.index()?;
        let conflicted = conflicted_paths(&index)?;
        let mut skip_conflicted = |file: &Path, _: &[u8]| {
            i32::from(conflicted.contains(file.as_os_str().as_encoded_bytes()))
        };
        index.add_all(
            std::iter::once(&"*"),
            git2::IndexAddOption::DEFAULT,
            Some(&mut skip_conflicted),
        )?;
        index.write()?;
        Ok(())
    })
}

/// Every path the index holds a conflict for, whichever side names it.
fn conflicted_paths(index: &git2::Index) -> Result<HashSet<Vec<u8>>, TrunkError> {
    let mut paths = HashSet::new();
    for conflict in index.conflicts()? {
        let conflict = conflict?;
        for entry in [conflict.ancestor, conflict.our, conflict.their]
            .into_iter()
            .flatten()
        {
            paths.insert(entry.path);
        }
    }

    Ok(paths)
}

/// Stage the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// As `stage_lines_inner`, for every changed line of the hunk.
pub fn stage_hunk_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    stage_lines_inner(
        path,
        file_path,
        shown,
        &shown.changed_lines(),
        state_map,
        options,
    )
}

/// Unstage the hunk the view showed from a file's staged diff.
///
/// # Errors
///
/// As `unstage_lines_inner`, for every changed line of the hunk.
pub fn unstage_hunk_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    unstage_lines_inner(
        path,
        file_path,
        shown,
        &shown.changed_lines(),
        state_map,
        options,
    )
}

/// Throw away the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// As `discard_lines_inner`, for every changed line of the hunk.
pub fn discard_hunk_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    discard_lines_inner(
        path,
        file_path,
        shown,
        &shown.changed_lines(),
        state_map,
        options,
    )
}

/// Restore the whole index to HEAD.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when HEAD will
/// not read or the index will not reset.
pub fn unstage_all_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        if is_head_unborn(repo) {
            let mut index = repo.index()?;
            index.clear()?;
            index.write()?;
        } else {
            let head_commit = repo.head()?.peel_to_commit()?;
            // A staged rename is one entry carrying both of its paths.
            let staged_paths: Vec<String> = get_status_inner(path, state_map)?
                .staged
                .into_iter()
                .flat_map(|f| std::iter::once(f.path).chain(f.old_path))
                .collect();
            if !staged_paths.is_empty() {
                repo.reset_default(
                    Some(head_commit.as_object()),
                    staged_paths.iter().map(String::as_str),
                )?;
            }
        }

        Ok(())
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DirtyCounts {
    pub staged: usize,
    pub unstaged: usize,
    pub conflicted: usize,
    // Per-status file counts, combined across staged + unstaged with each path
    // counted once (priority: conflicted > new > deleted > renamed > typechange > modified).
    pub modified: usize,
    pub new: usize,
    pub deleted: usize,
    pub renamed: usize,
    pub typechange: usize,
}

/// How many entries are staged, unstaged and untracked.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the status
/// walk fails, which includes a bare repository having no working tree.
pub fn get_dirty_counts_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<DirtyCounts, TrunkError> {
    let repo = state_map.open(path)?;
    let mut opts = working_tree_status_options();
    let statuses = repo.statuses(Some(&mut opts)).map_err(TrunkError::from)?;
    let mut staged = 0usize;
    let mut unstaged = 0usize;
    let mut conflicted = 0usize;
    let mut modified = 0usize;
    let mut new = 0usize;
    let mut deleted = 0usize;
    let mut renamed = 0usize;
    let mut typechange = 0usize;
    for entry in statuses.iter() {
        let s = entry.status();
        if s.intersects(STAGED_BITS) {
            staged += 1;
        }
        if s.intersects(UNSTAGED_BITS) {
            unstaged += 1;
        }
        // Classify each changed path into a single bucket by priority so the
        // per-status counts sum to the number of distinct dirty files.
        if s.intersects(Status::CONFLICTED) {
            conflicted += 1;
        } else if s.intersects(Status::INDEX_NEW | Status::WT_NEW) {
            new += 1;
        } else if s.intersects(Status::INDEX_DELETED | Status::WT_DELETED) {
            deleted += 1;
        } else if s.intersects(Status::INDEX_RENAMED | Status::WT_RENAMED) {
            renamed += 1;
        } else if s.intersects(Status::INDEX_TYPECHANGE | Status::WT_TYPECHANGE) {
            typechange += 1;
        } else if s.intersects(Status::INDEX_MODIFIED | Status::WT_MODIFIED) {
            modified += 1;
        }
    }

    Ok(DirtyCounts {
        staged,
        unstaged,
        conflicted,
        modified,
        new,
        deleted,
        renamed,
        typechange,
    })
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn discard_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || discard_file_inner(&path, &file_path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn discard_files(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || discard_files_inner(&path, &file_paths, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn discard_all(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || discard_all_inner(&path, &file_paths, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn get_dirty_counts(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<DirtyCounts, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || get_dirty_counts_inner(&path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e: TrunkError| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn get_status(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<WorkingTreeStatus, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || get_status_inner(&path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn stage_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || stage_file_inner(&path, &file_path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn unstage_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || unstage_file_inner(&path, &file_path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn stage_files(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || stage_files_inner(&path, &file_paths, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn unstage_files(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || unstage_files_inner(&path, &file_paths, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn stage_all(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || stage_all_inner(&path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn unstage_all(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<(), String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || unstage_all_inner(&path, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn stage_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, String> {
    let state_map = state.snapshot();
    let options = options.unwrap_or_default();
    activity
        .spawn_blocking(move || stage_hunk_inner(&path, &file_path, &hunk, &state_map, &options))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn unstage_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, String> {
    let state_map = state.snapshot();
    let options = options.unwrap_or_default();
    activity
        .spawn_blocking(move || unstage_hunk_inner(&path, &file_path, &hunk, &state_map, &options))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn discard_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, String> {
    let state_map = state.snapshot();
    let options = options.unwrap_or_default();
    activity
        .spawn_blocking(move || discard_hunk_inner(&path, &file_path, &hunk, &state_map, &options))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn stage_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, String> {
    let state_map = state.snapshot();
    let options = options.unwrap_or_default();
    activity
        .spawn_blocking(move || {
            stage_lines_inner(
                &path,
                &file_path,
                &hunk,
                &line_indices,
                &state_map,
                &options,
            )
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn unstage_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, String> {
    let state_map = state.snapshot();
    let options = options.unwrap_or_default();
    activity
        .spawn_blocking(move || {
            unstage_lines_inner(
                &path,
                &file_path,
                &hunk,
                &line_indices,
                &state_map,
                &options,
            )
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn discard_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    line_indices: Vec<u32>,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, String> {
    let state_map = state.snapshot();
    let options = options.unwrap_or_default();
    activity
        .spawn_blocking(move || {
            discard_lines_inner(
                &path,
                &file_path,
                &hunk,
                &line_indices,
                &state_map,
                &options,
            )
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// Stage selected lines of the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stale_hunk` when the file no
/// longer has the hunk the view showed, `patch_parse_failed` when the rebuilt patch will not
/// parse, and `line_apply_failed` when it will not apply.
pub fn stage_lines_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    line_indices: &[u32],
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        trunk_git::staging::stage_lines(
            repo,
            file_path.as_bytes(),
            |hunk| shown.matches(&diff_hunk_of(hunk.clone())),
            line_indices,
            options,
        )?;

        unstaged_outcome(repo, file_path)
    })
}

/// Unstage selected lines of the hunk the view showed from a file's staged diff.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stale_hunk` when the file no
/// longer has the hunk the view showed, `patch_parse_failed` when the rebuilt patch will not
/// parse, and `line_apply_failed` when it will not apply.
pub fn unstage_lines_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    line_indices: &[u32],
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        trunk_git::staging::unstage_lines(
            repo,
            file_path.as_bytes(),
            |hunk| shown.matches(&diff_hunk_of(hunk.clone())),
            line_indices,
            options,
        )?;

        staged_outcome(repo, file_path)
    })
}

/// Throw away selected lines of the hunk the view showed from a file's unstaged diff.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stale_hunk` when the file no
/// longer has the hunk the view showed, `patch_parse_failed` when the rebuilt patch will not
/// parse, and `line_apply_failed` when it will not apply.
pub fn discard_lines_inner(
    path: &str,
    file_path: &str,
    shown: &ShownHunk,
    line_indices: &[u32],
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        trunk_git::staging::discard_lines(
            repo,
            file_path.as_bytes(),
            |hunk| shown.matches(&diff_hunk_of(hunk.clone())),
            line_indices,
            options,
        )?;

        unstaged_outcome(repo, file_path)
    })
}

/// What a hunk or line action leaves of the file on the side it acted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct LineActionOutcome {
    /// Whether the file still differs on that side, counting the whitespace and mode
    /// changes the view can hide, so the view moves on only from a file that is done.
    pub file_still_changed: bool,
}

fn unstaged_outcome(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<LineActionOutcome, TrunkError> {
    let diff = unstaged_view_diff(repo, file_path, &DiffRequestOptions::default())?;

    Ok(LineActionOutcome {
        file_still_changed: diff.deltas().len() > 0,
    })
}

fn staged_outcome(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<LineActionOutcome, TrunkError> {
    let mut opts = new_diff_options();
    opts.pathspec(file_path);
    opts.disable_pathspec_match(true);

    let diff = repo.diff_tree_to_index(head_tree(repo)?.as_ref(), None, Some(&mut opts))?;

    Ok(LineActionOutcome {
        file_still_changed: diff.deltas().len() > 0,
    })
}
