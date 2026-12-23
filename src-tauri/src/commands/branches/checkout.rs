use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn checkout_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch_name: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        checkout_branch_inner(path, &branch_name, repos)
    })
    .await
}

/// Inner implementation of `checkout_branch` — separated for testability.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `branch_in_worktree` when
/// another worktree has the branch checked out, `dirty_workdir` when the checkout
/// would overwrite uncommitted changes, and the git error when the branch is missing
/// or HEAD will not move.
pub fn checkout_branch_inner(
    path: &str,
    branch_name: &BranchName,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    check_out_local(&state_map.open(path)?, branch_name)
}

pub(super) fn check_out_local(
    repo: &git2::Repository,
    branch_name: &BranchName,
) -> Result<(), TrunkError> {
    // libgit2 writes the branch's files before set_head refuses a branch another
    // worktree holds, which would leave this one showing the difference as edits.
    if let Some(holder) = trunk_git::worktree::held_elsewhere(repo, branch_name)? {
        return Err(TrunkError::new(
            Code::BranchInWorktree,
            format!(
                "{branch_name} is checked out in the worktree at {}, so this one was left as it was",
                holder.display()
            ),
        ));
    }

    let branch_ref = branch_name.ref_name();
    let (object, _reference) = repo.revparse_ext(&branch_ref)?;
    checkout_safely(repo, &object, || Ok(repo.set_head(&branch_ref)?))
}

/// Write `target`'s tree over the index and working tree, keeping every uncommitted
/// change it does not touch, then run `point_head`. No other writer in this process
/// runs until HEAD names the tree the index holds. git2 writes nothing when it refuses
/// on a conflict.
pub(crate) fn checkout_safely(
    repo: &git2::Repository,
    target: &git2::Object<'_>,
    point_head: impl FnOnce() -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    trunk_git::write_gate::hold(repo, |repo| {
        repo.checkout_tree(target, Some(git2::build::CheckoutBuilder::new().safe()))
            .map_err(classify_checkout_error)?;

        point_head()
    })
}

/// A safe checkout refuses with `Conflict` only when uncommitted work would be
/// overwritten, which the branch commands report as `dirty_workdir`.
fn classify_checkout_error(e: git2::Error) -> TrunkError {
    if e.code() == git2::ErrorCode::Conflict {
        return TrunkError::new(
            Code::DirtyWorkdir,
            "Working tree has uncommitted changes that this checkout would overwrite",
        );
    }

    e.into()
}
