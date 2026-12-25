//! The commands that open a repository in the window and close it again.

mod close_repo;
mod enclosing_repository;
mod force_close_repo;
mod open_repo;

use tauri::{AppHandle, Manager, Runtime};

use crate::background_fetch::BackgroundFetch;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, CommitStatsCache, RefVisibilityState, RepoState, RunningOp};
use crate::watcher::{self, WatcherState};

pub(crate) use close_repo::*;
pub(crate) use enclosing_repository::*;
pub(crate) use force_close_repo::*;
pub(crate) use open_repo::*;

/// Forget the repository open as `path`, cancel its background fetch, and stop
/// watching it. The open repositories stay locked while it is forgotten, so one opened
/// again meanwhile starts from nothing this leaves. The fetch is stopped after, since
/// stopping it can wait on a process of its own.
fn close<R: Runtime>(app: &AppHandle<R>, path: &RepoPath) {
    let state = app.state::<RepoState>();
    let mut repositories = state.0.lock().unwrap();

    app.state::<CommitCache>()
        .forget_with_visibility(path, &app.state::<RefVisibilityState>());
    repositories.forget(path);
    let fetching = app
        .state::<RunningOp>()
        .0
        .lock()
        .unwrap()
        .cancel_background(path);
    app.state::<BackgroundFetch>().forget(path);
    app.state::<CommitStatsCache>()
        .0
        .lock()
        .unwrap()
        .forget(path);
    watcher::stop_watcher(path, &app.state::<WatcherState>());

    drop(repositories);
    if let Some(fetching) = fetching {
        fetching.stop();
    }
}
