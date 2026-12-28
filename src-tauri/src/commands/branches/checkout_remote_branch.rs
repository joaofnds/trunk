use tauri::{AppHandle, Runtime};
use trunk_git::branch;
use trunk_git::branch_name::BranchName;
use trunk_git::checkout::{Checkout, EditsInTheWay};
use trunk_git::error::TrunkError;
use trunk_git::ref_name::RefName;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn checkout_remote_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    remote_ref: RefName,
    edits_in_the_way: EditsInTheWay,
    app: AppHandle<R>,
) -> Result<BranchName, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        branch::check_out_remote(
            repo,
            &remote_ref,
            Checkout {
                git: user_git::command,
                edits_in_the_way,
            },
        )
    })
    .await
}
