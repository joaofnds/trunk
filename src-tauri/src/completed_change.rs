use tauri::{AppHandle, Manager, Runtime};

use crate::activity::Activity;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, GraphRebuild, OpenRepo, RefVisibilityState};
use crate::watcher::{REPO_CHANGED, RepoChanged};

/// The change stands whatever happens here. Where its graph will not read, the windows are
/// told without one, so each reads the graph for itself and shows why it cannot.
pub(crate) async fn publish<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &RepoPath,
    session: u64,
    repository: OpenRepo,
) {
    let cache = app.state::<CommitCache>();
    let visibility = app.state::<RefVisibilityState>();
    let rebuilt = GraphRebuild::new(activity.clone(), &cache, &visibility)
        .rebuild_in_session(path.clone(), session, move || repository.read_graph())
        .await;
    if rebuilt.is_ok() {
        announce(app, path, session);
    } else {
        announce_failed(app, path, session);
    }
}

/// For a command that failed, which can have changed the repository first, as a pick that
/// stopped on a conflict has. Nothing says what it left, so each window reads for itself.
pub(crate) fn announce_failed<R: Runtime>(app: &AppHandle<R>, path: &RepoPath, session: u64) {
    app.state::<CommitCache>().invalidate(path);

    announce(app, path, session);
}

/// A repository closed since its opening `session` has no window left to tell.
pub(crate) fn announce<R: Runtime>(app: &AppHandle<R>, path: &RepoPath, session: u64) {
    let cache = app.state::<CommitCache>();
    if cache.session_id(path) != Some(session) {
        return;
    }

    let _ = REPO_CHANGED.emit(app, &RepoChanged::completed(path.clone(), &cache));
}
