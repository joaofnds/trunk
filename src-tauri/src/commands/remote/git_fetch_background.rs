use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;

use crate::background_fetch::{self, BackgroundFetch, FetchContext, FetchReport};
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, RefVisibilityState, RepoState, RunningOp};

/// Check all configured remotes without foreground dialogs.
/// The reservation spans worker exit and change-aware graph reconciliation.
#[tauri::command]
pub(crate) async fn git_fetch_background<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    interval_ms: u64,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    running: State<'_, RunningOp>,
    ref_visibility: State<'_, RefVisibilityState>,
    background: State<'_, BackgroundFetch>,
    app: AppHandle<R>,
) -> Result<FetchReport, TrunkError> {
    background_fetch::fetch(
        &path,
        interval_ms,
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
}
