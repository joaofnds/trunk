use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::RefVisibility;

use super::GraphResponse;
use crate::repo_path::RepoPath;
use crate::state::{GraphRebuild, PublishedGraphs, RefVisibilityState, RepoState};

#[tauri::command]
pub(crate) async fn set_ref_visibility(
    activity: crate::activity::Activity,
    path: RepoPath,
    visibility: RefVisibility,
    loaded: usize,
    state: State<'_, RepoState>,
    cache: State<'_, PublishedGraphs>,
    ref_visibility: State<'_, RefVisibilityState>,
) -> Result<GraphResponse, TrunkError> {
    let session = cache.capture_session(&path)?;
    let shown = GraphRebuild::new(activity, &cache, &ref_visibility)
        .set_visibility_in_session(&path, session, visibility, &state)
        .await?;

    Ok(GraphResponse::prefix(&shown, loaded))
}
