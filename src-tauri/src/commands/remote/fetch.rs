use tauri::{AppHandle, Manager, Runtime, State};
use trunk_git::error::TrunkError;

use super::command::RemoteCommand;
use crate::activity::Activity;
use crate::background_fetch::{
    self, BackgroundFetch, DEFAULT_FETCH_INTERVAL_MS, FetchContext, FetchReport,
};
use crate::state::{CommitCache, RefVisibilityState, RepoState, RunningOp};

/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn git_fetch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<Option<FetchReport>, String> {
    git_fetch_inner(&activity, &app, &path)
        .await
        .map_err(|e| e.to_json())
}

/// Fetch every remote, then rebuild the graph and report what each remote's fetch did,
/// or `None` when the repository closed while the fetch ran, since its report went with it.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `op_in_progress` while
/// another remote operation runs on it, `cancelled` when the user cancels the fetch,
/// a `git_*` code when the repository cannot be opened, `spawn_error` when a blocking
/// step cannot be joined, and otherwise the code [`classify_git_error`](super::classify_git_error) gives what git
/// said, such as `auth_failure` or `remote_error`.
pub async fn git_fetch_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
) -> Result<Option<FetchReport>, TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let slot = command.run_in_slot(&["fetch", "--all"]).await?;

    mark_remotes_checked(&command, slot.session).await;
    command.publish_graph(slot.session).await?;

    Ok(fetch_report(app, path))
}

/// What the last fetch of each of the repository's remotes did, or `None` when the
/// repository closed.
pub(super) fn fetch_report<R: Runtime>(app: &AppHandle<R>, path: &str) -> Option<FetchReport> {
    let session = app.state::<CommitCache>().session_id(path)?;

    Some(app.state::<BackgroundFetch>().report(path, session))
}

async fn mark_remotes_checked<R: Runtime>(command: &RemoteCommand<'_, R>, session: u64) {
    let Ok(names) = command.read(trunk_git::fetch::applicable_remotes).await else {
        return;
    };

    let service = command.app.state::<BackgroundFetch>();
    let cache = command.app.state::<CommitCache>();
    for name in names {
        service.checked(command.path, session, Some(&name), &cache);
    }
}

/// Check all configured remotes without foreground dialogs.
/// The reservation spans worker exit and change-aware graph reconciliation.
///
/// # Errors
///
/// Returns an error when the repository is closed or its fetch configuration cannot be read.
#[tauri::command]
pub async fn git_fetch_background<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    interval_ms: Option<u64>,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    running: State<'_, RunningOp>,
    ref_visibility: State<'_, RefVisibilityState>,
    background: State<'_, BackgroundFetch>,
    app: AppHandle<R>,
) -> Result<FetchReport, String> {
    background_fetch::fetch(
        &path,
        interval_ms.unwrap_or(DEFAULT_FETCH_INTERVAL_MS),
        FetchContext {
            activity: &activity,
            state: &state,
            cache: &cache,
            running: &running,
            visibility: &ref_visibility,
            service: &background,
            app: &app,
        },
    )
    .await
    .map_err(|error| error.to_json())
}
