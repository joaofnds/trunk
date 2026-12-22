mod save;

use std::path::{Path, PathBuf};

use super::on_repository;
use crate::state::{OpenRepos, RepoState};
use crate::types::StashEntry;
use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};

/// Kept apart: only pop can leave an entry behind, so only pop's message may say so.
const POP_CONFLICT_MESSAGE: &str = "Stash applied with conflicts. Resolve conflicts before continuing. Note: stash was NOT removed.";
const APPLY_CONFLICT_MESSAGE: &str =
    "Stash applied with conflicts. Resolve conflicts before continuing";

/// `stash@{n}` is a position in a stack anything can renumber — a second window,
/// a terminal, or this app on another tab. Resolving the caller's stash commit to
/// its current position at call time is what keeps an operation on the entry the
/// user picked; a stale position silently names a different one.
fn stash_index_of(repo: &mut git2::Repository, oid: &str) -> Result<usize, TrunkError> {
    let wanted = git2::Oid::from_str(oid)
        .map_err(|_| TrunkError::new(Code::StashNotFound, format!("Not a stash id: {oid}")))?;

    trunk_git::repository::stash_position(repo, wanted)?.ok_or_else(|| {
        TrunkError::new(
            Code::StashNotFound,
            "That stash is no longer in this repository. It was applied or dropped elsewhere.",
        )
    })
}

/// Every stash entry in the repository, newest first.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the
/// stash reflog will not enumerate.
pub fn list_stashes_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<Vec<StashEntry>, TrunkError> {
    let mut repo = state_map.open(path)?;
    let mut raw: Vec<(usize, String, git2::Oid)> = Vec::new();
    repo.stash_foreach(|idx, name, oid| {
        raw.push((idx, name.to_owned(), *oid));
        true
    })?;
    Ok(raw
        .into_iter()
        .map(|(idx, name, stash_oid)| {
            let parent_oid = repo
                .find_commit(stash_oid)
                .ok()
                .and_then(|c| c.parent_id(0).ok())
                .map(|o| o.to_string());
            StashEntry {
                index: idx,
                short_name: format!("stash@{{{idx}}}"),
                name,
                oid: stash_oid.to_string(),
                parent_oid,
            }
        })
        .collect())
}

/// Stash only the staged changes and return the rebuilt graph.
///
/// If nothing is staged, refuses and returns `nothing_to_stash`.
/// If staged and unstaged edits in a file cannot be cleanly separated, refuses and
/// returns `cannot_separate_changes` without modifying the worktree or index.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `nothing_to_stash` when the
/// index has no staged changes, `cannot_separate_changes` when changes cannot be separated,
/// `stash_incomplete` when the entry was written but the worktree could not be cleaned,
/// and the git error when the signature is unset or the stash will not write.
pub fn stash_save_inner(
    path: &str,
    message: &str,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;
    trunk_git::write_gate::hold(&repo, |repo| save::stash_staged_changes(repo, message))
}

/// One path the index stages over HEAD, with the entry to stage it again; `None` stages
/// a deletion.
struct StagedChange {
    path: PathBuf,
    entry: Option<git2::IndexEntry>,
}

fn staged_changes(
    repo: &git2::Repository,
    index: &git2::Index,
    head_tree: &git2::Tree,
) -> Result<Vec<StagedChange>, git2::Error> {
    let diff = repo.diff_tree_to_index(Some(head_tree), Some(index), None)?;
    Ok(diff
        .deltas()
        .filter_map(|delta| delta.new_file().path().map(Path::to_path_buf))
        .map(|path| {
            let entry = index.get_path(&path, 0);
            StagedChange { path, entry }
        })
        .collect())
}

/// Every path the stash would write: its worktree changes and its untracked files.
fn stash_paths(
    repo: &git2::Repository,
    stash: &git2::Commit,
) -> Result<std::collections::HashSet<PathBuf>, git2::Error> {
    let base = stash.parent(0)?.tree()?;
    let mut diffs = vec![repo.diff_tree_to_tree(Some(&base), Some(&stash.tree()?), None)?];
    if let Ok(untracked) = stash.parent(2) {
        diffs.push(repo.diff_tree_to_tree(None, Some(&untracked.tree()?), None)?);
    }
    Ok(diffs
        .iter()
        .flat_map(git2::Diff::deltas)
        .filter_map(|delta| delta.new_file().path().map(Path::to_path_buf))
        .collect())
}

/// libgit2 applies a stash that conflicts and leaves the conflicts in the index; an
/// apply that fails with a checkout conflict wrote nothing, because a change in the
/// worktree stood where the stash would write.
fn stash_apply_error(e: git2::Error, blocked: &[String]) -> TrunkError {
    if e.code() == git2::ErrorCode::Conflict {
        TrunkError::new(
            Code::StashOverwritesChanges,
            format!(
                "Applying this stash would overwrite your changes to {}. Commit, stash or discard them, then try again.",
                blocked.join(", ")
            ),
        )
    } else {
        TrunkError::from(e)
    }
}

/// Apply a stash over whatever is staged and leave it staged, as `git stash apply` does.
///
/// libgit2 refuses any index that differs from HEAD, so the apply runs against HEAD's
/// entries in memory, and the staged entries go back once it has written the index.
/// The index on disk keeps the staged set until that write. A stash that writes a staged
/// path is refused before anything changes, since git would merge the two and putting
/// the staged entry back over that path would hide the stash's change. The caller holds
/// the repository's write gate, from finding the stash's position to the last write.
fn apply_keeping_staged(
    repo: &mut git2::Repository,
    oid: &str,
    index: usize,
) -> Result<(), TrunkError> {
    let mut repo_index = repo.index().map_err(TrunkError::from)?;
    let staged = unstage_in_memory(repo, &mut repo_index, oid)?;
    let mut blocked = Vec::new();
    let applied = {
        let mut checkout = git2::build::CheckoutBuilder::new();
        checkout
            .notify_on(git2::CheckoutNotificationType::CONFLICT)
            .notify(|_, path, _, _, _| {
                blocked.extend(path.map(|path| path.display().to_string()));
                true
            });
        let mut options = git2::StashApplyOptions::new();
        options.checkout_options(checkout);
        repo.stash_apply(index, Some(&mut options))
    };
    applied.map_err(|e| stash_apply_error(e, &blocked))?;

    for change in staged {
        match change.entry {
            Some(entry) => repo_index.add(&entry),
            None => repo_index.remove_path(&change.path),
        }
        .map_err(TrunkError::from)?;
    }
    repo_index.write().map_err(TrunkError::from)
}

/// Point the in-memory index at HEAD's entries and return what it staged over them,
/// leaving the index file alone.
fn unstage_in_memory(
    repo: &git2::Repository,
    repo_index: &mut git2::Index,
    oid: &str,
) -> Result<Vec<StagedChange>, TrunkError> {
    let head_tree = repo
        .head()
        .and_then(|head| head.peel_to_tree())
        .map_err(TrunkError::from)?;
    if repo_index.has_conflicts() {
        return Err(TrunkError::new(
            Code::UnresolvedConflicts,
            "Resolve the conflicts in progress before applying a stash.",
        ));
    }
    let staged = staged_changes(repo, repo_index, &head_tree).map_err(TrunkError::from)?;
    if staged.is_empty() {
        return Ok(staged);
    }

    let written = git2::Oid::from_str(oid)
        .and_then(|oid| repo.find_commit(oid))
        .and_then(|stash| stash_paths(repo, &stash))
        .map_err(TrunkError::from)?;
    let overlap: Vec<String> = staged
        .iter()
        .filter(|change| written.contains(&change.path))
        .map(|change| change.path.display().to_string())
        .collect();
    if !overlap.is_empty() {
        return Err(TrunkError::new(
            Code::StashOverlapsStaged,
            format!(
                "This stash changes files you have staged: {}. Commit or unstage them, then try again.",
                overlap.join(", ")
            ),
        ));
    }

    repo_index.read_tree(&head_tree).map_err(TrunkError::from)?;
    Ok(staged)
}

/// Apply a stash and drop it, keeping it when the apply conflicts.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stash_not_found` when `oid` is
/// no longer in the stash reflog, `conflict_state` when the apply conflicts,
/// and the git error otherwise.
pub fn stash_pop_inner(path: &str, oid: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let mut repo = state_map.open(path)?;
    // Held from finding the stash to dropping it: a stash saved in between would take
    // the position, and the drop would throw away the stash just saved.
    trunk_git::write_gate::hold(&mut repo, |repo| {
        let index = stash_index_of(repo, oid)?;
        // Apply and drop separately rather than `stash_pop`: git2's pop drops the entry
        // even when it applied with conflicts, leaving the user's stashed work nowhere
        // once they clear the conflict markers. Real `git stash pop` keeps it, and so
        // does this.
        apply_keeping_staged(repo, oid, index)?;
        if trunk_git::repository::has_unmerged_paths(repo)? {
            return Err(TrunkError::new(Code::ConflictState, POP_CONFLICT_MESSAGE));
        }
        repo.stash_drop(index).map_err(TrunkError::from)
    })
}

/// Apply a stash, leaving it in the reflog.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stash_not_found` when `oid` is
/// no longer in the stash reflog, `conflict_state` when the apply conflicts,
/// and the git error otherwise.
pub fn stash_apply_inner(path: &str, oid: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let mut repo = state_map.open(path)?;
    trunk_git::write_gate::hold(&mut repo, |repo| {
        let index = stash_index_of(repo, oid)?;
        apply_keeping_staged(repo, oid, index)?;
        if trunk_git::repository::has_unmerged_paths(repo)? {
            return Err(TrunkError::new(Code::ConflictState, APPLY_CONFLICT_MESSAGE));
        }
        Ok(())
    })
}

/// Drop a stash without applying it.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stash_not_found` when `oid` is
/// no longer in the stash reflog, and the git error when the drop fails.
pub fn stash_drop_inner(path: &str, oid: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let mut repo = state_map.open(path)?;
    trunk_git::write_gate::hold(&mut repo, |repo| {
        let index = stash_index_of(repo, oid)?;
        repo.stash_drop(index).map_err(TrunkError::from)
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_stashes(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<StashEntry>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        list_stashes_inner(&path, repos)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stash_save<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        stash_save_inner(path, &message, repos)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stash_pop<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        stash_pop_inner(path, &oid, repos)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stash_apply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        stash_apply_inner(path, &oid, repos)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stash_drop<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        stash_drop_inner(path, &oid, repos)
    })
    .await
}
