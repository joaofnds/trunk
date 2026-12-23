use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use crate::state::OpenRepos;
use crate::user_git::{UserGit, refusal};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn fast_forward_to<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    target_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        fast_forward_to_inner(path, target_oid, repos)
    })
    .await
}

/// Fast-forward the checked-out branch to `target_oid`, refusing anything that
/// is not a fast-forward.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `merge_error` when `git` will not
/// run, and `not_fast_forward` carrying git's own message when the merge is
/// not a fast-forward.
pub fn fast_forward_to_inner(
    path: &str,
    target_oid: CommitId,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;

    state_map.hold_for_git(path, |_| {
        let output = UserGit::in_dir(path_buf)
            .args(["merge", "--ff-only", "--", &target_oid.to_string()])
            .output()
            .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;
        if !output.status.success() {
            return Err(TrunkError::new(Code::NotFastForward, refusal(&output)));
        }

        Ok(())
    })
}
