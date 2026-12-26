use tauri::{Manager, Runtime};
use trunk_git::error::TrunkError;

use super::command::RemoteCommand;
use crate::background_fetch::{BackgroundFetch, FetchReport};
use crate::state::{PublishedGraphs, SessionId};

/// Fetch every remote, then rebuild the graph and report what each remote's fetch did,
/// or `None` when the repository closed while the fetch ran, since its report went with it.
///
/// # Errors
///
/// Returns `op_in_progress` while another remote operation runs on it, `cancelled` when
/// the user cancels the fetch, a `git_*` code when the repository cannot be opened,
/// `spawn_error` when a blocking step cannot be joined, and otherwise the code
/// [`classify_git_error`](crate::user_git::classify_git_error) gives what git said, such as
/// `auth_failure` or `remote_error`.
pub async fn every_remote<R: Runtime>(
    command: &RemoteCommand<'_, R>,
) -> Result<Option<FetchReport>, TrunkError> {
    let slot = command.run_in_slot(&["fetch", "--all"]).await?;

    mark_remotes_checked(command, slot.session).await;
    command.publish_graph(slot.session).await;

    Ok(report(command))
}

/// What the last fetch of each of the repository's remotes did, or `None` when the
/// repository closed.
#[must_use]
pub(crate) fn report<R: Runtime>(command: &RemoteCommand<'_, R>) -> Option<FetchReport> {
    let session = command
        .app
        .state::<PublishedGraphs>()
        .session_id(command.path)?;

    Some(
        command
            .app
            .state::<BackgroundFetch>()
            .report(command.path, session),
    )
}

async fn mark_remotes_checked<R: Runtime>(command: &RemoteCommand<'_, R>, session: SessionId) {
    let Ok(names) = command
        .in_repository(|repo| trunk_git::fetch::applicable_remotes(repo))
        .await
    else {
        return;
    };

    let service = command.app.state::<BackgroundFetch>();
    let cache = command.app.state::<PublishedGraphs>();
    for name in names {
        service.checked_by_user(command.path, session, &name, &cache);
    }
}
