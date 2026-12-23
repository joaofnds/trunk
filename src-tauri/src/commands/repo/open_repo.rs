use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository;

use crate::state::{CommitCache, GraphRead, GraphRebuild, OpenRepo, RefVisibilityState, RepoState};
use crate::watcher;

/// Open a repository, cache its first graph, and start watching it. It returns
/// without waiting for the watch, which reports its own failure.
///
/// # Errors
///
/// Returns `spawn_error` when the blocking task cannot be joined, and
/// the git error when the path is not a repository this app can open.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn open_repo<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, RefVisibilityState>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    // Nothing has pushed a visibility for a repo being opened, so this first graph shows
    // every ref. The frontend loads the stored set from prefs, pushes it, and refreshes.
    cache.open_session(&path);
    let opening_session = cache.session_id(&path);
    let rebuild = GraphRebuild::new(activity.clone(), &cache, &ref_visibility);
    let path_buf = PathBuf::from(&path);
    // The repository is registered with the memo its first capture filled, so the next
    // capture reads only what changed.
    let entry = OpenRepo::new(path_buf.clone());
    let opening = entry.clone();
    rebuild
        .rebuild(path.clone(), move || -> Result<GraphRead, TrunkError> {
            repository::validate_and_open(opening.location())?;
            opening.read_graph()
        })
        .await?;

    let mut repositories = state.0.lock().unwrap();
    if cache.session_id(&path) != opening_session {
        return Err(TrunkError::new(
            Code::NotOpen,
            "Repository session was closed",
        ));
    }
    repositories.register(path.clone(), entry);
    let watching = watcher::watch_in_background(path_buf, app.clone());
    drop(repositories);

    if let Err(error) = watching {
        eprintln!("{path} is not watched: {error}");
        let _ = app.emit(
            watcher::WATCH_UNAVAILABLE,
            watcher::WatchUnavailable { repo: path },
        );
    }

    Ok(())
}
