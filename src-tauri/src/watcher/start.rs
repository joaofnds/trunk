use std::path::{Path, PathBuf};

use notify::RecommendedWatcher;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_watch::git_dirs::GitDirs;
use trunk_watch::registration;
use trunk_watch::roots::watched_paths;
use trunk_watch::writers::Writers;

use super::repo_watcher::RepoWatcher;
use super::routing::{ChangeRouter, Routed};
use super::watches::WatcherState;

/// The event that tells the frontend a repository is open but unwatched.
pub const WATCH_UNAVAILABLE: &str = "watch-unavailable";

/// The `watch-unavailable` payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WatchUnavailable {
    pub repo: String,
}

/// Watch `path` from a thread of its own.
///
/// The caller never waits on the platform registering the watch, which on macOS
/// waits on fseventsd and can take tens of seconds. A `stop_watcher` after this call
/// cancels the start, so call it under the lock that registers the repository as open,
/// which `close_repo` holds while it stops the watch. Once recorded, the watch reports
/// the whole repository as changed, since nothing changed before it began is reported.
/// A watch that cannot register emits `watch-unavailable`.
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
        .name("trunk watch start".to_string())
        .spawn(move || finish_watch(&path, &watching, start, register));

    if started.is_err() {
        state.watches.lock().unwrap().finish(&repo, start);
    }
    started.map(Some)
}

/// Register the watch on `path` and record it, unless its start `start` was cancelled.
fn finish_watch<R, F>(path: &Path, app: &AppHandle<R>, start: u64, register: F)
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()>,
{
    let state = app.state::<WatcherState>();
    let repo = path.to_string_lossy().to_string();
    let registered = watch_repository(path, app.clone(), &state, register);
    let mut watches = state.watches.lock().unwrap();
    if !watches.finish(&repo, start) {
        return;
    }

    match registered {
        Ok(repo_watcher) => {
            repo_watcher.catch_up();
            watches.live.insert(repo, repo_watcher);
        }
        Err(error) => {
            drop(watches);
            eprintln!("{repo} is not watched: {}", error.message);
            let _ = app.emit(WATCH_UNAVAILABLE, WatchUnavailable { repo });
        }
    }
}

/// A started watch on `path` and, where they lie outside it, its Git directories.
fn watch_repository<R, F>(
    path: &Path,
    app: AppHandle<R>,
    state: &WatcherState,
    register: F,
) -> Result<RepoWatcher, TrunkError>
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()>,
{
    let (git, writers) = open_for_watching(path).unzip();
    let paths = match &git {
        Some(git) => watched_paths(path, git).map_err(unwatchable)?,
        None => vec![path.to_path_buf()],
    };

    let repository = path.to_path_buf();
    let reconciliations = state.reconciliations.clone();
    let mut repo_watcher = RepoWatcher::start(writers, move || {
        let mut router = ChangeRouter::new(&repository, git, app, reconciliations);
        move |changed| match router.route(changed) {
            Routed::Nothing => false,
            // The reconciliation runs detached; the next batch must not wait on it.
            Routed::Published(reconcile) => {
                drop(reconcile);
                true
            }
        }
    })
    .map_err(|_| {
        TrunkError::new(
            Code::WatcherUnavailable,
            "Repository watcher could not start",
        )
    })?;

    register(&mut repo_watcher.watcher, &paths).map_err(unwatchable)?;
    Ok(repo_watcher)
}

fn unwatchable(error: impl std::fmt::Display) -> TrunkError {
    TrunkError::new(
        Code::WatcherUnavailable,
        format!("Repository could not be watched: {error}"),
    )
}

/// The git directories of the worktree at `path`, and where to look for a writer
/// midway through it, read from one open of the repository.
pub(super) fn open_for_watching(path: &Path) -> Option<(GitDirs, Writers)> {
    let repo = git2::Repository::open(path).ok()?;
    let git = GitDirs::of(&repo).ok()?;
    let writers = Writers::of(&repo);
    Some((git, writers))
}

/// Stop watching `path`, or cancel its watch's start. A path with no watch is not an error.
///
/// # Panics
///
/// Panics when the watcher lock is poisoned.
pub fn stop_watcher(path: &str, state: &WatcherState) {
    state.watches.lock().unwrap().stop(path);
}

#[cfg(test)]
mod tests;
