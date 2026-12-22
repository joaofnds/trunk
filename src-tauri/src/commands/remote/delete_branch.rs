use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::remote_tracking::Remotes;

use super::command::RemoteCommand;
use crate::activity::Activity;

/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn delete_remote_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch_name: String,
    app: AppHandle<R>,
) -> Result<(), String> {
    delete_remote_branch_inner(&activity, &app, &path, &branch_name)
        .await
        .map_err(|e| e.to_json())
}

/// Delete `branch_name`, a remote-tracking name such as `origin/feature`, from its
/// remote, then rebuild the graph.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository or it closes during the
/// delete, `invalid_ref` when no one remote tracks `branch_name`, `op_in_progress` while
/// another remote operation runs on it, `cancelled` when the user cancels the
/// delete, a `git_*` code when the repository cannot be opened, `spawn_error` when a
/// blocking step cannot be joined, and otherwise the code [`classify_git_error`](super::classify_git_error)
/// gives what git said, such as `push_declined` when a hook or the server refuses
/// it, `auth_failure` or `remote_error`.
pub async fn delete_remote_branch_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    branch_name: &str,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let tracking = branch_name.to_owned();
    let source = command
        .read(move |repo| {
            Remotes::read(repo).source_of(&tracking).ok_or_else(|| {
                TrunkError::new(
                    "invalid_ref",
                    format!("{tracking} is not a branch of a configured remote"),
                )
            })
        })
        .await?;

    command
        .run(&["push", "--delete", "--", &source.remote, &source.branch])
        .await
}
