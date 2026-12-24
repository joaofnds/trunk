use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use notify::RecommendedWatcher;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use trunk_watch::registration;
use trunk_watch::watch::Watch;

use super::routing::ChangeRouter;
use super::watches::WatcherState;

/// The event that tells the frontend a repository is open but unwatched.
pub(crate) const WATCH_UNAVAILABLE: &str = "watch-unavailable";

/// The `watch-unavailable` payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct WatchUnavailable {
    pub repo: String,
}

/// Watch `path` from a thread of its own.
///
/// The caller never waits on the platform registering the watch, which on macOS
/// waits on fseventsd and can take tens of seconds. A `stop_watcher` after this call
/// cancels the start, so call it under the lock that registers the repository as open,
/// which `close_repo` holds while it stops the watch. Once recorded, the watch reports
/// the whole repository as changed, since nothing changed before it began is reported.
/// A watch that cannot start emits `watch-unavailable`.
///
/// # Errors
///
/// Returns the error from spawning the thread, after which nothing is watched.
///
/// # Panics
///
/// Panics when the watcher lock is poisoned.
pub fn watch_in_background<R: Runtime>(path: PathBuf, app: AppHandle<R>) -> std::io::Result<()> {
    watch_in_background_with_registration(path, app, registration::register).map(drop)
}

pub(super) fn watch_in_background_with_registration<R, F>(
    path: PathBuf,
    app: AppHandle<R>,
    register: F,
) -> std::io::Result<Option<std::thread::JoinHandle<()>>>
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()> + Send + 'static,
{
    let state = app.state::<WatcherState>();
    if !state.enabled {
        return Ok(None);
    }

    let repo = path.to_string_lossy().to_string();
    let start = state.watches.lock().unwrap().begin(repo.clone());
    let watching = app.clone();
    let started = std::thread::Builder::new()
        .name("trunk repo watch".to_string())
        .spawn(move || {
            if let Some(watch) = finish_watch(&path, &watching, start, register) {
                follow(watch, &path, watching);
            }
        });

    if started.is_err() {
        state.watches.lock().unwrap().finish(&repo, start);
    }
    started.map(Some)
}

/// Register the watch on `path` and record it, unless its start `start` was cancelled.
fn finish_watch<R, F>(path: &Path, app: &AppHandle<R>, start: u64, register: F) -> Option<Watch>
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()>,
{
    let state = app.state::<WatcherState>();
    let repo = path.to_string_lossy().to_string();
    let registered = Watch::of(path, register);
    let mut watches = state.watches.lock().unwrap();
    if !watches.finish(&repo, start) {
        return None;
    }

    match registered {
        Ok(watch) => {
            watches.record(repo, watch.requests());
            Some(watch)
        }
        Err(error) => {
            drop(watches);
            eprintln!("{repo} is not watched: {error}");
            let _ = app.emit(WATCH_UNAVAILABLE, WatchUnavailable { repo });
            None
        }
    }
}

/// Tells the subscribers of the repository at `path` of its changes until its watch stops.
fn follow<R: Runtime>(watch: Watch, path: &Path, app: AppHandle<R>) {
    let reconciliations = app.state::<WatcherState>().reconciliations.clone();
    let router = ChangeRouter::new(path, watch.git_dirs(), app, reconciliations);

    watch.follow(|batch| {
        // The reconciliation runs detached; the next batch must not wait on it.
        drop(router.route(batch));
        ControlFlow::Continue(())
    });
}

/// Stop watching `path`, or cancel its watch's start. A path with no watch is not an error.
///
/// # Panics
///
/// Panics when the watcher lock is poisoned.
pub(crate) fn stop_watcher(path: &str, state: &WatcherState) {
    state.watches.lock().unwrap().stop(path);
}

#[cfg(test)]
mod tests;
