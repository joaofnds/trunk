use tauri::State;
use trunk_git::error::TrunkError;

use super::GraphResponse;
use crate::repo_path::RepoPath;
use crate::state::CommitCache;

/// Reads the graph from its top again, as deep as the `loaded` rows the caller holds.
#[tauri::command]
pub(crate) async fn get_graph_prefix(
    _activity: crate::activity::Activity,
    path: RepoPath,
    loaded: usize,
    cache: State<'_, CommitCache>,
) -> Result<GraphResponse, TrunkError> {
    cache.read_versioned(&path, None, |graph, version| {
        GraphResponse::prefix(graph, loaded, version)
    })
}

#[cfg(test)]
mod tests;
