use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use crate::state::OpenRepos;
use crate::user_git::UserGit;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn reset_to_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    mode: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        reset_to_commit_inner(path, &oid, &mode, repos)
    })
    .await
}

/// Reset HEAD to a commit in soft, mixed or hard mode.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_mode` when `mode` is not
/// one of soft, mixed or hard, and `reset_error` carrying git's own message
/// when `git` will not run or the reset fails.
pub fn reset_to_commit_inner(
    path: &str,
    oid: &str,
    mode: &str,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let location = state_map.path_for(path)?;

    let valid_modes = ["soft", "mixed", "hard"];
    if !valid_modes.contains(&mode) {
        return Err(TrunkError::new(
            Code::InvalidMode,
            format!("Invalid reset mode: {mode}"),
        ));
    }

    state_map.hold_for_git(path, |_| {
        UserGit::in_dir(location)
            .args(["reset", &format!("--{mode}"), oid])
            .run(Code::ResetError)
    })
}
