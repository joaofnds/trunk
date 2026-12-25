use tauri::State;
use trunk_git::error::TrunkError;

use super::GraphResponse;
use crate::repo_path::RepoPath;
use crate::state::CommitCache;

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
