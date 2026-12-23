use git2::BranchType;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::worktree::WorktreeRemoval;

use super::deletions::{Deletion, Deletions};
use super::hold::open_tabs;
use super::on_repository;
use super::restore::head_target;
use super::settings_edit::{Settings, SettingsEdit};
use crate::state::OpenRepos;
use serde::Serialize;
use ts_rs::TS;

/// A local branch as its delete found it. An undo names the delete by `deletion`, and
/// the backend puts the branch back with the settings it kept under that number.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct DeletedBranch {
    pub deletion: u64,
    pub name: BranchName,
    pub tip: String,
    /// Where HEAD was when the branch went, or None on an unborn HEAD. Undo takes the
    /// delete back before a commit only while HEAD is still here.
    pub head_oid: Option<String>,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch_name: BranchName,
    worktree: Option<WorktreeRemoval>,
    app: AppHandle<R>,
) -> Result<DeletedBranch, TrunkError> {
    let handle = app.clone();

    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        delete_branch_inner(
            path,
            &branch_name,
            worktree.as_ref(),
            &handle.state::<Deletions>(),
            repos,
        )
    })
    .await
}

/// Delete a local branch.
///
/// The linked worktree that holds it goes first when `worktree` names the one the user
/// agreed to remove. The delete goes into `deletions` with the branch's settings, for an
/// undo to put back.
///
/// Rejects deletion of the currently checked-out (HEAD) branch.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `cannot_delete_head` when
/// `branch_name` is the checked-out branch, the git error when the branch is missing
/// or it or its settings will not delete, every error `trunk_git::worktree::remove`
/// names, `worktree_changed` when no removal was accepted and a worktree has the branch
/// checked out or is rebasing or bisecting it, and `branch_not_deleted` when the
/// worktree went but the branch would not.
pub fn delete_branch_inner(
    path: &str,
    branch_name: &BranchName,
    worktree: Option<&WorktreeRemoval>,
    deletions: &Deletions,
    state_map: &OpenRepos,
) -> Result<DeletedBranch, TrunkError> {
    let repo = state_map.open(path)?;
    let mut branch = repo.find_branch(branch_name.as_str(), BranchType::Local)?;
    delete_found(
        &repo,
        &mut branch,
        branch_name,
        worktree,
        deletions,
        state_map,
        path,
    )
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn redo_branch_delete<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch_name: BranchName,
    expected_tip: CommitId,
    app: AppHandle<R>,
) -> Result<DeletedBranch, TrunkError> {
    let handle = app.clone();

    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        redo_branch_delete_inner(
            path,
            &branch_name,
            expected_tip,
            &handle.state::<Deletions>(),
            repos,
        )
    })
    .await
}

/// Delete `branch_name` again after an undo restored it, while it still points at
/// `expected_tip`.
///
/// The delete itself refuses a ref that moved after that check, since
/// libgit2 deletes a ref only while it holds the value it was read with.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `redo_missing` when the branch
/// is gone, `redo_stale` when it has moved, since the redo would take commits the undone
/// delete never held, and every error `delete_branch_inner` names.
pub fn redo_branch_delete_inner(
    path: &str,
    branch_name: &BranchName,
    expected_tip: CommitId,
    deletions: &Deletions,
    state_map: &OpenRepos,
) -> Result<DeletedBranch, TrunkError> {
    let stale = || {
        TrunkError::new(
            Code::RedoStale,
            format!("The branch '{branch_name}' has moved since the undo, so it was not deleted"),
        )
    };
    let repo = state_map.open(path)?;
    let mut branch = match repo.find_branch(branch_name.as_str(), BranchType::Local) {
        Ok(branch) => branch,
        Err(error) if error.code() == git2::ErrorCode::NotFound => {
            return Err(TrunkError::new(
                Code::RedoMissing,
                format!("The branch '{branch_name}' is already gone"),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if branch.get().peel_to_commit()?.id() != expected_tip.oid() {
        return Err(stale());
    }
    delete_found(
        &repo,
        &mut branch,
        branch_name,
        None,
        deletions,
        state_map,
        path,
    )
    .map_err(|error| {
        if error.code == Code::GitModified {
            stale()
        } else {
            error
        }
    })
}

fn delete_found(
    repo: &git2::Repository,
    branch: &mut git2::Branch<'_>,
    branch_name: &BranchName,
    worktree: Option<&WorktreeRemoval>,
    deletions: &Deletions,
    state_map: &OpenRepos,
    path: &str,
) -> Result<DeletedBranch, TrunkError> {
    let head_name = repo
        .head()
        .ok()
        .and_then(|h| h.shorthand().ok().map(str::to_owned));
    if head_name.as_deref() == Some(branch_name.as_str()) {
        return Err(TrunkError::new(
            Code::CannotDeleteHead,
            "Cannot delete the currently checked-out branch",
        ));
    }

    let tip = branch.get().peel_to_commit()?.id();
    let head = head_target(repo)?;
    let settings = if let Some(worktree) = worktree {
        trunk_git::worktree::remove(repo, branch_name, worktree, &open_tabs(state_map))?;
        delete_unused(repo, branch, branch_name, state_map).map_err(|error| {
            TrunkError::new(
                Code::BranchNotDeleted,
                format!(
                    "the worktree at {} was removed but the branch could not be deleted: {}",
                    worktree.path, error.message
                ),
            )
        })?
    } else {
        delete_unused(repo, branch, branch_name, state_map)?
    };
    let deletion = deletions.keep(Deletion {
        path: path.to_owned(),
        name: branch_name.clone(),
        tip,
        settings,
    });
    Ok(DeletedBranch {
        deletion,
        name: branch_name.clone(),
        tip: tip.to_string(),
        head_oid: head.map(|oid| oid.to_string()),
    })
}

/// Delete `branch` and its settings, handing the settings back, refusing while any
/// worktree has it checked out or is rebasing or bisecting it, as git does.
fn delete_unused(
    repo: &git2::Repository,
    branch: &mut git2::Branch<'_>,
    name: &BranchName,
    state_map: &OpenRepos,
) -> Result<Settings, TrunkError> {
    trunk_git::worktree::ensure_not_held(repo, name, &open_tabs(state_map))?;

    SettingsEdit::apply(repo, |edit| {
        let settings = edit.clear(name)?;
        branch.get_mut().delete()?;
        Ok(settings)
    })
}
