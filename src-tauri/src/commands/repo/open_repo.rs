use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository;

use crate::repo_path::RepoPath;
use crate::state::{
    GraphRead, GraphRebuild, OpenRepo, PublishedGraphs, RefVisibilityState, RepoState,
};
use crate::watcher;

#[tauri::command]
pub(crate) async fn open_repo<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
    cache: State<'_, PublishedGraphs>,
    ref_visibility: State<'_, RefVisibilityState>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    // Nothing has pushed a visibility for a repo being opened, so this first graph shows
    // every ref. The frontend loads the stored set from prefs, pushes it, and refreshes.
    cache.open_session(&path);
    let opening_session = cache.session_id(&path);
    let rebuild = GraphRebuild::new(activity.clone(), &cache, &ref_visibility);
    let entry = OpenRepo::new(path.location().to_path_buf());
    let opening = entry.clone();
    rebuild
        .rebuild(path.clone(), move || -> Result<GraphRead, TrunkError> {
            let handle = repository::validate_and_open(opening.location())?;
            opening.read_graph_through(handle)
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
    let watching = watcher::watch_in_background(path.clone(), app.clone());
    drop(repositories);

    if let Err(error) = watching {
        eprintln!("{path} is not watched: {error}");
        watcher::WATCH_UNAVAILABLE.emit(&app, &watcher::WatchUnavailable { repo: path });
    }

    Ok(())
}
