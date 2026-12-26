use tauri::{AppHandle, Manager, Runtime};

use crate::activity::{Activity, ActivityError};
use crate::repo_changed::{RepoChanged, publish_worktree_change};
use crate::state::{REVIEWS_CHANGED, RepoState};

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
        publish_worktree_change(app, &RepoChanged::whole_repo(path.clone()));
    }
    REVIEWS_CHANGED.emit(app, &None);

    Ok(())
}
