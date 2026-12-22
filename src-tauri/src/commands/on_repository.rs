//! What every command on a repository does around its own work.

use tauri::{AppHandle, Emitter, Manager, Runtime};
use trunk_git::error::TrunkError;

use crate::activity::Activity;
use crate::state::{CommitCache, GraphRebuild, OpenRepos, RefVisibilityState, RepoState};
use crate::watcher::RepoChanged;

/// Runs `work` off the async runtime, answering a failure as the JSON the frontend parses.
pub(crate) async fn blocking<T: Send + 'static>(
    activity: &Activity,
    work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    activity.run_blocking(work).await.map_err(|e| e.to_json())
}

/// Runs `work` against the repositories open now.
pub(crate) async fn read<T: Send + 'static>(
    activity: &Activity,
    state: &RepoState,
    work: impl FnOnce(&OpenRepos) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    let open_repos = state.snapshot();
    blocking(activity, move || work(&open_repos)).await
}

/// Runs `work`, which changes the repository open as `path`, then publishes the graph it
/// leaves and tells every window. A failed `work` publishes nothing.
pub(crate) async fn change<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: String,
    work: impl FnOnce(&OpenRepos, &str) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    let cache = app.state::<CommitCache>();
    let visibility = app.state::<RefVisibilityState>();
    let handle = app.clone();
    let repo_path = path.clone();
    let (_, value) = GraphRebuild::new(activity.clone(), &cache, &visibility)
        .rebuild_carrying(path.clone(), move || {
            // Read once this change's turn comes, so a tab opened while it waited is
            // still one of the tabs `work` must not take a worktree from.
            let open_repos = handle.state::<RepoState>().snapshot();
            let value = work(&open_repos, &repo_path)?;

            Ok((open_repos.read_graph(&repo_path)?, value))
        })
        .await
        .map_err(|e| e.to_json())?;

    announce(app, path);
    Ok(value)
}

/// Runs `work`, which changes files or the index and no ref, then tells every window. The
/// published graph still holds, and the windows hear of the change now instead of when the
/// watcher sees it.
pub(crate) async fn change_files<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: String,
    work: impl FnOnce(&OpenRepos, &str) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    let repo_path = path.clone();
    let value = read(activity, &app.state::<RepoState>(), move |repos| {
        work(repos, &repo_path)
    })
    .await?;

    announce(app, path);
    Ok(value)
}

fn announce<R: Runtime>(app: &AppHandle<R>, path: String) {
    let changed = RepoChanged::completed(path, &app.state::<CommitCache>());
    let _ = app.emit("repo-changed", changed);
}
