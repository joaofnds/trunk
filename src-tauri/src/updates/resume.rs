use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::activity::{Activity, ActivityError};
use crate::state::RepoState;
use crate::watcher::{RepoChanged, publish_worktree_change};

/// Refresh what other programs may have changed while Trunk was closed to new work.
///
/// # Errors
///
/// Returns busy unless ordinary work has reopened.
///
/// # Panics
///
/// Panics if managed repository state is missing or a shared state lock is poisoned.
pub fn resume_after_update<R: Runtime>(app: &AppHandle<R>) -> Result<(), ActivityError> {
    let _activity = Activity::for_app(app)?;
    let repositories = app.state::<RepoState>().snapshot();
    for (path, _) in repositories.locations() {
        let _ = publish_worktree_change(app, RepoChanged::whole_repo(path));
    }
    let _ = app.emit("reviews-changed", ());

    Ok(())
}
