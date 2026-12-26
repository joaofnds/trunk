use tauri::State;
use trunk_git::error::TrunkError;

use super::GraphResponse;
use crate::repo_path::RepoPath;
use crate::state::PublishedGraphs;

#[tauri::command]
pub(crate) async fn get_graph_prefix(
    _activity: crate::activity::Activity,
    path: RepoPath,
    loaded: usize,
    cache: State<'_, PublishedGraphs>,
) -> Result<GraphResponse, TrunkError> {
    Ok(GraphResponse::prefix(&cache.versioned(&path)?, loaded))
}

#[cfg(test)]
mod tests;
