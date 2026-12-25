use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use crate::activity::Activity;
use crate::completed_change;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, OpenRepos, RepoState};
use crate::watcher::{REPO_CHANGED, RepoChanged};

pub(crate) async fn blocking<T: Send + 'static>(
    activity: &Activity,
    work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    activity.run_blocking(work).await
}

pub(crate) async fn run<T: Send + 'static>(
    activity: &Activity,
    state: &RepoState,
    path: RepoPath,
    work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    read(activity, state, move |open_repos| {
        work(&mut open_repos.open(&path)?)
    })
    .await
}

pub(crate) async fn read<T: Send + 'static>(
    activity: &Activity,
    state: &RepoState,
    work: impl FnOnce(&OpenRepos) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    let open_repos = state.snapshot();
    blocking(activity, move || work(&open_repos)).await
}

/// Nothing that reads or lays out the graph waits for `work`, whose git may run the user's
/// hooks for as long as they take.
pub(crate) async fn change<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: RepoPath,
    work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    change_among_open(activity, app, path, move |repos, path| {
        work(&mut repos.open(path)?)
    })
    .await
}

pub(crate) async fn change_among_open<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: RepoPath,
    work: impl FnOnce(&OpenRepos, &RepoPath) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    let open_repos = app.state::<RepoState>().snapshot();
    let repository = open_repos.repository(&path)?.clone();
    let session = app.state::<CommitCache>().capture_session(&path)?;

    let addressed = path.clone();
    let value = blocking(activity, move || work(&open_repos, &addressed)).await?;

    completed_change::publish(activity, app, &path, session, repository).await;
    Ok(value)
}

/// For `work` that changes files or the index and no ref, so the published graph still
/// holds.
pub(crate) async fn change_files<R: Runtime, T: Send + 'static>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: RepoPath,
    work: impl FnOnce(&mut git2::Repository) -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    let value = run(activity, &app.state::<RepoState>(), path.clone(), work).await?;

    announce(app, path);
    Ok(value)
}

fn announce<R: Runtime>(app: &AppHandle<R>, path: RepoPath) {
    let changed = RepoChanged::completed(path, &app.state::<CommitCache>());
    let _ = REPO_CHANGED.emit(app, &changed);
}
