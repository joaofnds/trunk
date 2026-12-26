use tauri::{AppHandle, Manager, Runtime};

use crate::activity::Activity;
use crate::repo_changed::{REPO_CHANGED, RepoChanged};
use crate::state::{GraphRebuild, OpenRepo, PublishedGraphs, RefVisibilityState, RepoSession};

/// The change stands whatever happens here. Where its graph will not read, the windows are
/// told without one, so each reads the graph for itself and shows why it cannot.
pub(crate) async fn publish<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    session: RepoSession<'_>,
    repository: OpenRepo,
) {
    let cache = app.state::<PublishedGraphs>();
    let visibility = app.state::<RefVisibilityState>();
    let rebuilt = GraphRebuild::new(activity.clone(), &cache, &visibility)
        .rebuild_in_session(session, move || repository.read_graph())
        .await;
    if rebuilt.is_ok() {
        announce(app, session);
    } else {
        announce_failed(app, session);
    }
}

/// For a command that failed, which can have changed the repository first, as a pick that
/// stopped on a conflict has. Nothing says what it left, so each window reads for itself.
pub(crate) fn announce_failed<R: Runtime>(app: &AppHandle<R>, session: RepoSession<'_>) {
    app.state::<PublishedGraphs>().invalidate(session.path);

    announce(app, session);
}

pub(crate) fn announce<R: Runtime>(app: &AppHandle<R>, session: RepoSession<'_>) {
    let cache = app.state::<PublishedGraphs>();
    if !cache.is_open(session) {
        return;
    }

    REPO_CHANGED.emit(app, &RepoChanged::completed(session.path.clone(), &cache));
}
