use tauri::State;
use trunk_git::error::TrunkError;

use super::GraphResponse;
use crate::activity::Activity;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, GraphRebuild, OpenRepos, RefVisibilityState, RepoState};

/// Brings the graph up to date and answers its rows, as deep as the `loaded` ones
/// the caller holds.
///
/// Answers `None` when the caller already shows them, at `shown_revision`, since a
/// saved file seldom changes a row and a deep graph is megabytes. A caller that shows
/// no graph gives 0, which no revision is.
#[tauri::command]
pub(crate) async fn refresh_commit_graph(
    activity: crate::activity::Activity,
    path: RepoPath,
    loaded: usize,
    shown_revision: u64,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, RefVisibilityState>,
) -> Result<Option<GraphResponse>, TrunkError> {
    let session = cache.capture_session(&path)?;
    let state_map = state.snapshot();
    refresh_graph_in_session(
        &activity,
        &path,
        Shown {
            rows: loaded,
            revision: shown_revision,
        },
        state_map,
        &cache,
        &ref_visibility,
        session,
    )
    .await
}

/// The graph a caller has on screen.
struct Shown {
    rows: usize,
    revision: u64,
}

async fn refresh_graph_in_session(
    activity: &Activity,
    path: &RepoPath,
    shown: Shown,
    state_map: OpenRepos,
    cache: &CommitCache,
    ref_visibility: &RefVisibilityState,
    session: u64,
) -> Result<Option<GraphResponse>, TrunkError> {
    let rebuild = GraphRebuild::new(activity.clone(), cache, ref_visibility);
    let repository = state_map.repository(path)?.clone();
    rebuild
        .refresh_worktree_in_session(path.to_owned(), repository, session)
        .await?;

    cache.read_versioned(path, None, |graph, version| {
        (shown.revision != version.revision)
            .then(|| GraphResponse::prefix(graph, shown.rows, version))
    })
}

#[cfg(test)]
mod tests;
