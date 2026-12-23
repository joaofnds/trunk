//! What every command on a repository does around its own work.

use tauri::{AppHandle, Emitter, Manager, Runtime};
use trunk_git::error::TrunkError;

use crate::activity::Activity;
use crate::state::{CommitCache, GraphRebuild, OpenRepos, RefVisibilityState, RepoState};
use crate::watcher::RepoChanged;

/// Runs `work` off the async runtime.
pub(crate) async fn blocking<T: Send + 'static>(
    activity: &Activity,
    work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    activity.run_blocking(work).await
}

/// Runs `work` on the repository open as `path`.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and whatever `work` returns.
pub(crate) async fn run<T: Send + 'static>(
    activity: &Activity,
    state: &RepoState,
    path: String,
    work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    read(activity, state, move |open_repos| {
        work(&mut open_repos.open(&path)?)
    })
    .await
}

/// Runs `work` against the repositories open now.
pub(crate) async fn read<T: Send + 'static>(
    activity: &Activity,
    state: &RepoState,
    work: impl FnOnce(&OpenRepos) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    let open_repos = state.snapshot();
    blocking(activity, move || work(&open_repos)).await
}

/// Runs `work`, which changes the repository open as `path`, then publishes the graph it
/// leaves and tells every window. A failed `work` publishes nothing.
pub(crate) async fn change<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: String,
    work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    change_among_open(activity, app, path, move |repos, path| {
        work(&mut repos.open(path)?)
    })
    .await
}

/// As [`change`], for `work` that needs every open repository.
pub(crate) async fn change_among_open<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: String,
    work: impl FnOnce(&OpenRepos, &str) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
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
        .await?;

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
) -> Result<T, TrunkError> {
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
