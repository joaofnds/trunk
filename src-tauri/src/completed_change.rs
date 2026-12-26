use tauri::{AppHandle, Manager, Runtime};

use crate::activity::Activity;
use crate::repo_changed::{REPO_CHANGED, RepoChanged};
use crate::repo_path::RepoPath;
use crate::state::{GraphRebuild, OpenRepo, PublishedGraphs, RefVisibilityState, SessionId};

/// The change stands whatever happens here. Where its graph will not read, the windows are
/// told without one, so each reads the graph for itself and shows why it cannot.
pub(crate) async fn publish<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &RepoPath,
    session: SessionId,
    repository: OpenRepo,
) {
    let cache = app.state::<PublishedGraphs>();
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
pub(crate) fn announce_failed<R: Runtime>(app: &AppHandle<R>, path: &RepoPath, session: SessionId) {
    app.state::<PublishedGraphs>().invalidate(path);

    announce(app, path, session);
}

pub(crate) fn announce<R: Runtime>(app: &AppHandle<R>, path: &RepoPath, session: SessionId) {
    let cache = app.state::<PublishedGraphs>();
    if cache.session_id(path) != Some(session) {
        return;
    }

    REPO_CHANGED.emit(app, &RepoChanged::completed(path.clone(), &cache));
}
