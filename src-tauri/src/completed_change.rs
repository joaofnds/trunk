use tauri::{AppHandle, Manager, Runtime};

use crate::activity::Activity;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, GraphRebuild, OpenRepo, RefVisibilityState};
use crate::watcher::{REPO_CHANGED, RepoChanged};

/// Publishes the graph a completed change left in `repository`, the one open as `path`,
/// and tells every window.
///
/// The change stands whatever happens here. Where its graph will not read, the windows
/// are told without one, so each reads the graph for itself and shows why it cannot. A
/// repository closed since its opening `session` has no window left to tell.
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
    if cache.session_id(path) != Some(session) {
        return;
    }
    if rebuilt.is_err() {
        cache.invalidate(path);
    }

    let _ = REPO_CHANGED.emit(app, &RepoChanged::completed(path.clone(), &cache));
}
