use tauri::State;
use trunk_git::error::TrunkError;

use super::GraphResponse;
use crate::activity::Activity;
use crate::repo_path::RepoPath;
use crate::state::{
    GraphRebuild, GraphRevision, OpenRepos, PublishedGraphs, RefVisibilityState, RepoState,
    SessionId,
};

/// Answers `None` when the caller already shows the graph, at `shown_revision`, since a
/// saved file seldom changes a row and a deep graph is megabytes. A caller that shows no
/// graph gives 0, which no revision is.
#[tauri::command]
pub(crate) async fn refresh_commit_graph(
    activity: crate::activity::Activity,
    path: RepoPath,
    loaded: usize,
    shown_revision: GraphRevision,
    state: State<'_, RepoState>,
    cache: State<'_, PublishedGraphs>,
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

struct Shown {
    rows: usize,
    revision: GraphRevision,
}

async fn refresh_graph_in_session(
    activity: &Activity,
    path: &RepoPath,
    shown: Shown,
    state_map: OpenRepos,
    cache: &PublishedGraphs,
    ref_visibility: &RefVisibilityState,
    session: SessionId,
) -> Result<Option<GraphResponse>, TrunkError> {
    let rebuild = GraphRebuild::new(activity.clone(), cache, ref_visibility);
    let repository = state_map.repository(path)?.clone();
    rebuild
        .refresh_worktree_in_session(path.to_owned(), repository, session)
        .await?;

    let latest = cache.versioned(path)?;

    Ok((shown.revision != latest.revision).then(|| GraphResponse::prefix(&latest, shown.rows)))
}

#[cfg(test)]
mod tests;
