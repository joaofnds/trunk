use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::RefVisibility;

use super::{GraphResponse, PAGE};
use crate::state::{CommitCache, GraphRebuild, RefVisibilityState, RepoState};

/// Record which refs the user has hidden for a repository and rebuild its graph.
///
/// The hidden set is published with the graph for this opening session, so later
/// rebuilds keep the same refs hidden. The frontend persists it to preferences.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn set_ref_visibility(
    activity: crate::activity::Activity,
    path: String,
    visibility: RefVisibility,
    loaded: usize,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, RefVisibilityState>,
) -> Result<GraphResponse, TrunkError> {
    let session = cache.capture_session(&path)?;
    GraphRebuild::new(activity, &cache, &ref_visibility)
        .set_visibility_in_session(&path, session, visibility, &state, |graph, version| {
            GraphResponse::cached(graph, 0, loaded.max(PAGE), version)
        })
        .await
}
