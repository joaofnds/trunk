#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::state::{CommitCache, OpenRepos, RepoState};
use crate::types::StashEntry;
use crate::watcher::RepoChanged;
use tauri::{AppHandle, Emitter, Runtime, State};
use trunk_git::commit::summary;
use trunk_git::error::TrunkError;
use trunk_git::repository::display_git_path;
use trunk_git::staging::git_path;

/// Kept apart: only pop can leave an entry behind, so only pop's message may say so.
const POP_CONFLICT_MESSAGE: &str = "Stash applied with conflicts. Resolve conflicts before continuing. Note: stash was NOT removed.";
const APPLY_CONFLICT_MESSAGE: &str =
    "Stash applied with conflicts. Resolve conflicts before continuing";

/// The stash entry is written before the worktree is cleaned, so a failure while
/// cleaning leaves the staged work in the entry as well as in the index. Writing the
/// entry last would instead leave it only in the index, over a worktree already
/// reverted, where one ordinary unstage destroys it.
///
/// The remedy is deliberately only "fix the cause and stash again": by the time this
/// fires, earlier files in the plan may already be reverted, and their staged content
/// then lives only in the index and this entry. Dropping the entry would put that
/// content one unstage from loss.
fn incomplete_message(cause: &std::io::Error) -> String {
    format!(
        "The stash was created and holds your staged changes, but the working tree could not be cleaned: {cause}. Your changes are still staged. Fix the cause, then stash again."
    )
}

/// A planned worktree modification during stash creation.
enum PlanAction {
    WriteFile {
        path: PathBuf,
        content: Vec<u8>,
        mode: u32,
    },
    DeleteFile {
        path: PathBuf,
    },
}

/// `stash@{n}` is a position in a stack anything can renumber — a second window,
/// a terminal, or this app on another tab. Resolving the caller's stash commit to
/// its current position at call time is what keeps an operation on the entry the
/// user picked; a stale position silently names a different one.
fn stash_index_of(repo: &mut git2::Repository, oid: &str) -> Result<usize, TrunkError> {
    let wanted = git2::Oid::from_str(oid)
        .map_err(|_| TrunkError::new("stash_not_found", format!("Not a stash id: {oid}")))?;

    trunk_git::repository::stash_position(repo, wanted)?.ok_or_else(|| {
        TrunkError::new(
            "stash_not_found",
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
) -> Result<crate::state::GraphRead, TrunkError> {
    let repo = state_map.open(path)?;
    trunk_git::write_gate::hold(&repo, |repo| stash_staged_changes(repo, message))?;

    state_map.read_graph(path)
}

/// Write a stash of what the index stages over HEAD, then take those changes out of the
/// working tree and the index, leaving every unstaged edit in place.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn stash_staged_changes(repo: &git2::Repository, message: &str) -> Result<(), TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new("bare_repo", "Cannot stash in a bare repository"))?
        .to_path_buf();

    let head = match repo.head() {
        Ok(h) => h,
        Err(e) if e.code() == git2::ErrorCode::UnbornBranch => {
            return Err(TrunkError::new(
                "unborn_branch",
                "Cannot create a stash before the initial commit.",
            ));
        }
        Err(e) => return Err(TrunkError::from(e)),
    };
    let head_commit = head.peel_to_commit().map_err(TrunkError::from)?;
    let head_tree = head_commit.tree().map_err(TrunkError::from)?;

    let mut index = repo.index().map_err(TrunkError::from)?;
    if index.has_conflicts() {
        return Err(TrunkError::new(
            "conflicted_index",
            "Cannot stash while there are unresolved merge conflicts. Resolve conflicts first.",
        ));
    }
    let index_tree_oid = index.write_tree().map_err(TrunkError::from)?;
    if index_tree_oid == head_tree.id() {
        return Err(TrunkError::new(
            "nothing_to_stash",
            "Nothing to stash. Stage changes first.",
        ));
    }

    let mut status_opts = trunk_git::status::dirty_status_options();
    let statuses = repo
        .statuses(Some(&mut status_opts))
        .map_err(TrunkError::from)?;

    let mut plan = Vec::new();
    let mut unseparated_conflicts = Vec::new();

    for entry in statuses.iter() {
        let status = entry.status();
        if !status.intersects(trunk_git::status::STAGED_BITS) {
            continue;
        }
        let rel_path = git_path(entry.path_bytes())?;

        let wt_diverges = status.intersects(trunk_git::status::UNSTAGED_BITS);

        if wt_diverges {
            // Worktree diverges from index: three-way merge
            // ancestor = index blob
            // ours = worktree bytes
            // theirs = HEAD blob
            let index_blob_opt = match index.get_path(rel_path, 0) {
                Some(idx_entry) => repo.find_blob(idx_entry.id).ok(),
                None => None,
            };

            let wt_bytes_opt = if status.intersects(git2::Status::WT_DELETED) {
                None
            } else {
                std::fs::read(workdir.join(rel_path)).ok()
            };

            let (head_blob_opt, head_mode) = head_tree.get_path(rel_path).map_or_else(
                |_| (None, 0o100_644),
                |head_entry| {
                    let mode = head_entry.filemode().cast_unsigned();
                    let blob = head_entry
                        .to_object(repo)
                        .ok()
                        .and_then(|obj| obj.into_blob().ok());
                    (blob, mode)
                },
            );

            match (index_blob_opt, wt_bytes_opt, head_blob_opt) {
                (Some(idx_blob), Some(wt_bytes), Some(head_blob)) => {
                    let mut a_in = git2::MergeFileInput::new();
                    a_in.content(idx_blob.content()).path(rel_path);
                    let mut o_in = git2::MergeFileInput::new();
                    o_in.content(&wt_bytes).path(rel_path);
                    let mut t_in = git2::MergeFileInput::new();
                    t_in.content(head_blob.content()).path(rel_path);

                    match git2::merge_file(&a_in, &o_in, &t_in, None) {
                        Ok(res) if res.is_automergeable() => {
                            plan.push(PlanAction::WriteFile {
                                path: rel_path.to_path_buf(),
                                content: res.content().to_vec(),
                                mode: head_mode,
                            });
                        }
                        _ => {
                            unseparated_conflicts.push(display_git_path(entry.path_bytes()).0);
                        }
                    }
                }
                _ => {
                    unseparated_conflicts.push(display_git_path(entry.path_bytes()).0);
                }
            }
        } else {
            // Worktree matches index: write HEAD blob back, or delete file if not in HEAD.
            match head_tree.get_path(rel_path) {
                Ok(head_entry) => {
                    let head_obj = head_entry.to_object(repo).map_err(TrunkError::from)?;
                    let head_blob = head_obj.as_blob().ok_or_else(|| {
                        TrunkError::new("git_error", "HEAD tree entry is not a blob")
                    })?;
                    plan.push(PlanAction::WriteFile {
                        path: rel_path.to_path_buf(),
                        content: head_blob.content().to_vec(),
                        mode: head_entry.filemode().cast_unsigned(),
                    });
                }
                Err(e) if e.code() == git2::ErrorCode::NotFound => {
                    plan.push(PlanAction::DeleteFile {
                        path: rel_path.to_path_buf(),
                    });
                }
                Err(e) => return Err(TrunkError::from(e)),
            }
        }
    }

    if !unseparated_conflicts.is_empty() {
        unseparated_conflicts.sort();
        unseparated_conflicts.dedup();
        let file_list = unseparated_conflicts.join(", ");
        return Err(TrunkError::new(
            "cannot_separate_changes",
            format!(
                "Cannot separate staged and unstaged changes in {file_list}. Commit or discard the unstaged changes to these files, then stash."
            ),
        ));
    }

    let sig = repo.signature().map_err(TrunkError::from)?;
    let branch = if head.is_branch() {
        head.shorthand().unwrap_or("HEAD")
    } else {
        "HEAD"
    };
    let head_oid_str = head_commit.id().to_string();
    let abbrev = &head_oid_str[..7.min(head_oid_str.len())];
    let subject = summary(&head_commit);
    let base = format!("{branch}: {abbrev} {subject}");

    let trimmed = message.trim();
    let stash_msg = if trimmed.is_empty() {
        format!("WIP on {base}")
    } else if trimmed.starts_with("On ") || trimmed.starts_with("WIP on ") {
        trimmed.to_owned()
    } else {
        format!("On {branch}: {trimmed}")
    };

    let index_tree = repo.find_tree(index_tree_oid).map_err(TrunkError::from)?;
    let index_commit_oid = repo
        .commit(
            None,
            &sig,
            &sig,
            &format!("index on {base}\n"),
            &index_tree,
            &[&head_commit],
        )
        .map_err(TrunkError::from)?;
    let index_commit = repo
        .find_commit(index_commit_oid)
        .map_err(TrunkError::from)?;

    let stash_commit_oid = repo
        .commit(
            None,
            &sig,
            &sig,
            &format!("{stash_msg}\n"),
            &index_tree,
            &[&head_commit, &index_commit],
        )
        .map_err(TrunkError::from)?;

    repo.reference_ensure_log("refs/stash")
        .map_err(TrunkError::from)?;
    repo.reference("refs/stash", stash_commit_oid, true, &stash_msg)
        .map_err(TrunkError::from)?;

    for action in plan {
        match action {
            PlanAction::WriteFile {
                path,
                content,
                mode,
            } => {
                let target = workdir.join(path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                }
                // Removing first is what keeps the write below from following a symlink
                // still sitting here, into a file the plan never named.
                if target.is_symlink() || target.is_file() {
                    std::fs::remove_file(&target)
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                }
                #[cfg(unix)]
                if (mode & 0o170_000) == 0o120_000 {
                    let link_target = std::str::from_utf8(&content).map_err(|_| {
                        TrunkError::new(
                            "stash_incomplete",
                            incomplete_message(&std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "the symlink target is not valid UTF-8",
                            )),
                        )
                    })?;
                    std::os::unix::fs::symlink(link_target, &target)
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                } else {
                    std::fs::write(&target, &content)
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode))
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                }
                #[cfg(not(unix))]
                {
                    std::fs::write(&target, &content)
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                }
            }
            PlanAction::DeleteFile { path } => {
                let target = workdir.join(path);
                if target.is_symlink() || target.is_file() {
                    std::fs::remove_file(&target)
                        .map_err(|e| TrunkError::new("stash_incomplete", incomplete_message(&e)))?;
                }
                let mut curr = target.parent();
                while let Some(parent) = curr {
                    if parent == workdir {
                        break;
                    }
                    if std::fs::remove_dir(parent).is_err() {
                        break;
                    }
                    curr = parent.parent();
                }
            }
        }
    }

    let mut index = repo.index().map_err(TrunkError::from)?;
    index.read_tree(&head_tree).map_err(TrunkError::from)?;
    index.write().map_err(TrunkError::from)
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
            "stash_overwrites_changes",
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
            "unresolved_conflicts",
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
            "stash_overlaps_staged",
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
pub fn stash_pop_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<crate::state::GraphRead, TrunkError> {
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
            return Err(TrunkError::new("conflict_state", POP_CONFLICT_MESSAGE));
        }
        repo.stash_drop(index).map_err(TrunkError::from)
    })?;

    state_map.read_graph(path)
}

/// Apply a stash, leaving it in the reflog.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stash_not_found` when `oid` is
/// no longer in the stash reflog, `conflict_state` when the apply conflicts,
/// and the git error otherwise.
pub fn stash_apply_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<crate::state::GraphRead, TrunkError> {
    let mut repo = state_map.open(path)?;
    trunk_git::write_gate::hold(&mut repo, |repo| {
        let index = stash_index_of(repo, oid)?;
        apply_keeping_staged(repo, oid, index)?;
        if trunk_git::repository::has_unmerged_paths(repo)? {
            return Err(TrunkError::new("conflict_state", APPLY_CONFLICT_MESSAGE));
        }
        Ok(())
    })?;

    state_map.read_graph(path)
}

/// Drop a stash without applying it.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `stash_not_found` when `oid` is
/// no longer in the stash reflog, and the git error when the drop fails.
pub fn stash_drop_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<crate::state::GraphRead, TrunkError> {
    let mut repo = state_map.open(path)?;
    trunk_git::write_gate::hold(&mut repo, |repo| {
        let index = stash_index_of(repo, oid)?;
        repo.stash_drop(index).map_err(TrunkError::from)
    })?;

    state_map.read_graph(path)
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
pub async fn list_stashes(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<StashEntry>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || list_stashes_inner(&path, &state_map))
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
pub async fn stash_save<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: String,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, crate::state::RefVisibilityState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let rebuild = crate::state::GraphRebuild::new(activity.clone(), &cache, &ref_visibility);
    let state_map = state.snapshot();
    let path_clone = path.clone();
    rebuild
        .rebuild(path.clone(), move || {
            stash_save_inner(&path_clone, &message, &state_map)
        })
        .await
        .map_err(|e| e.to_json())?;

    let _ = app.emit("repo-changed", RepoChanged::completed(path, &cache));
    Ok(())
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
pub async fn stash_pop<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, crate::state::RefVisibilityState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let rebuild = crate::state::GraphRebuild::new(activity.clone(), &cache, &ref_visibility);
    let state_map = state.snapshot();
    let path_clone = path.clone();
    rebuild
        .rebuild(path.clone(), move || {
            stash_pop_inner(&path_clone, &oid, &state_map)
        })
        .await
        .map_err(|e| e.to_json())?;

    let _ = app.emit("repo-changed", RepoChanged::completed(path, &cache));
    Ok(())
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
pub async fn stash_apply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, crate::state::RefVisibilityState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let rebuild = crate::state::GraphRebuild::new(activity.clone(), &cache, &ref_visibility);
    let state_map = state.snapshot();
    let path_clone = path.clone();
    rebuild
        .rebuild(path.clone(), move || {
            stash_apply_inner(&path_clone, &oid, &state_map)
        })
        .await
        .map_err(|e| e.to_json())?;

    let _ = app.emit("repo-changed", RepoChanged::completed(path, &cache));
    Ok(())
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
pub async fn stash_drop<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, crate::state::RefVisibilityState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let rebuild = crate::state::GraphRebuild::new(activity.clone(), &cache, &ref_visibility);
    let state_map = state.snapshot();
    let path_clone = path.clone();
    rebuild
        .rebuild(path.clone(), move || {
            stash_drop_inner(&path_clone, &oid, &state_map)
        })
        .await
        .map_err(|e| e.to_json())?;

    let _ = app.emit("repo-changed", RepoChanged::completed(path, &cache));
    Ok(())
}
