use tauri::{AppHandle, Manager, Runtime};
use trunk_git::branch::{self, DeletedBranch, Deletions};
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;
use trunk_git::worktree::WorktreeRemoval;

use super::on_repository;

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
        let repo = repos.open(path)?;
        let open_tabs = repos.canonical_locations();
        let deletions = handle.state::<Deletions>();

        if let Some(worktree) = &worktree {
            return branch::delete_with_worktree(
                &repo,
                &branch_name,
                worktree,
                &open_tabs,
                &deletions,
            );
        }

        branch::delete(&repo, &branch_name, &open_tabs, &deletions)
    })
    .await
}
