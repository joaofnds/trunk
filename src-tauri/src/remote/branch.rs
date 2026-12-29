use tauri::Runtime;
use trunk_git::error::{Code, TrunkError};
use trunk_git::ref_name::RefName;
use trunk_git::remote_tracking::Remotes;

use super::command::RemoteCommand;

/// # Errors
///
/// Returns `not_open` when the repository closes during the delete, `invalid_ref` when no
/// one remote tracks `branch_name`, `op_in_progress` while another remote operation runs
/// on it, `cancelled` when the user cancels the delete, a `git_*` code when the
/// repository cannot be opened, `spawn_error` when a blocking step cannot be joined, and
/// otherwise the code [`remote_failure::classify`](trunk_git::remote_failure::classify) gives what git
/// said, such as `push_declined` when a hook or the server refuses it, `auth_failure` or
/// `remote_error`.
pub async fn delete<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    branch_name: RefName,
) -> Result<(), TrunkError> {
    let source = command
        .in_repository(move |repo| {
            Remotes::read(repo)?.source_of(&branch_name).ok_or_else(|| {
                TrunkError::new(
                    Code::InvalidRef,
                    format!("{branch_name} is not a branch of a configured remote"),
                )
            })
        })
        .await?;

    command
        .run(&["push", "--delete", "--", &source.remote.0, &source.branch])
        .await?;

    Ok(())
}
